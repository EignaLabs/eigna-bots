import Foundation
import XCTest
@testable import EignaBots

private final class MockURLProtocol: URLProtocol, @unchecked Sendable {
    nonisolated(unsafe) static var handler: ((URLRequest) throws -> (HTTPURLResponse, Data))?

    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }

    override func startLoading() {
        guard let handler = Self.handler else {
            client?.urlProtocol(self, didFailWithError: URLError(.badServerResponse))
            return
        }
        do {
            let (response, data) = try handler(request)
            client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
            client?.urlProtocol(self, didLoad: data)
            client?.urlProtocolDidFinishLoading(self)
        } catch {
            client?.urlProtocol(self, didFailWithError: error)
        }
    }

    override func stopLoading() {}
}

final class APIContractDecodingTests: XCTestCase {
    private func makeMockClient(
        handler: @escaping (URLRequest) throws -> (HTTPURLResponse, Data)
    ) -> EignaAPIClient {
        MockURLProtocol.handler = handler
        let config = URLSessionConfiguration.ephemeral
        config.protocolClasses = [MockURLProtocol.self]
        return EignaAPIClient(baseURL: "https://api.eigna.ai", session: URLSession(configuration: config))
    }

    func testBillingTrialStatusAndStripePortalContracts() async throws {
        let statusJSON = """
        {
          "org_id": "org_123",
          "plan": "pro",
          "display_name": "Pro Cloud",
          "is_unlimited": false,
          "is_trial": true,
          "grant_source": "trial",
          "trial_ends_at": "2026-12-23T00:00:00Z",
          "trial_days_remaining": 14,
          "has_stripe_billing": true,
          "limits": {
            "max_cloud_vms": 4,
            "monthly_vm_hours_cap": 200,
            "sustained_concurrency": 6,
            "burst_concurrency": 12,
            "rpm_cap": 180,
            "monthly_training_gpu_hours_cap": 10,
            "price_eur_cents": 4900,
            "excl_vat": true,
            "allow_included_dedicated_48gb": false
          }
        }
        """
        let portalJSON = #"{"portal_url":"https://billing.stripe.com/p/session/test_123"}"#

        let client = makeMockClient { req in
            XCTAssertEqual(req.value(forHTTPHeaderField: "X-Eigna-Protocol"), "eigna/1")
            XCTAssertEqual(req.value(forHTTPHeaderField: "X-Eigna-Origin"), "eigna-bots-ios")
            let url = req.url!
            if url.path == "/v1/billing/cloud/status" {
                return (HTTPURLResponse(url: url, statusCode: 200, httpVersion: nil, headerFields: nil)!, Data(statusJSON.utf8))
            }
            if url.path == "/v1/billing/cloud/portal" {
                return (HTTPURLResponse(url: url, statusCode: 200, httpVersion: nil, headerFields: nil)!, Data(portalJSON.utf8))
            }
            return (HTTPURLResponse(url: url, statusCode: 404, httpVersion: nil, headerFields: nil)!, Data())
        }

        let auth = EignaAuthCredentials(sessionCookie: "__Host-eigna=tok_abc")
        let status = try await client.fetchCloudBillingStatus(auth: auth)
        XCTAssertTrue(status.isTrial)
        XCTAssertEqual(status.trialDaysRemaining, 14)
        XCTAssertTrue(status.hasStripeBilling)
        XCTAssertEqual(status.trialBannerText, "Trial · 14d left · No card required")

        let portal = try await client.createBillingPortalSession(auth: auth)
        XCTAssertEqual(portal.portalUrl, "https://billing.stripe.com/p/session/test_123")
    }

    func testRoutines247ListAndRunContracts() async throws {
        let listJSON = """
        {
          "object": "list",
          "data": [
            {
              "id": "rt-morning",
              "bot_id": "bot-ops",
              "bot_name": "Operations Bot",
              "group_id": null,
              "title": "Morning Brief",
              "instruction": "Summarize inbox and calendar",
              "cron": "30 8 * * 1-5",
              "interval_minutes": null,
              "timezone": "Europe/Madrid",
              "enabled": true,
              "run_when_offline": true,
              "model": "eigna-base",
              "target_vm_id": "vm-01",
              "last_run_at": "2026-12-09T07:30:00Z",
              "last_run_status": "succeeded",
              "last_output_preview": "All clear",
              "next_run_at": "2026-12-10T07:30:00Z",
              "updated_at": "2026-12-09T07:30:01Z"
            }
          ]
        }
        """
        let runJSON = """
        {
          "run_id": "run-01",
          "routine_id": "rt-morning",
          "bot_id": "bot-ops",
          "bot_name": "Operations Bot",
          "group_id": null,
          "title": "Morning Brief",
          "trigger": "manual",
          "status": "succeeded",
          "model": "eigna-base",
          "output": "Inbox triaged.",
          "output_preview": "Inbox triaged.",
          "error_code": null,
          "duration_ms": 940,
          "ran_at": "2026-12-09T08:00:00Z"
        }
        """

        let client = makeMockClient { req in
            let url = req.url!
            if url.path == "/v1/bots/routines" {
                return (HTTPURLResponse(url: url, statusCode: 200, httpVersion: nil, headerFields: nil)!, Data(listJSON.utf8))
            }
            if url.path == "/v1/bots/routines/rt-morning/run" {
                return (HTTPURLResponse(url: url, statusCode: 200, httpVersion: nil, headerFields: nil)!, Data(runJSON.utf8))
            }
            return (HTTPURLResponse(url: url, statusCode: 404, httpVersion: nil, headerFields: nil)!, Data())
        }

        let auth = EignaAuthCredentials(sessionCookie: "__Host-eigna=tok_abc")
        let list = try await client.listRoutines(auth: auth)
        XCTAssertEqual(list.count, 1)
        XCTAssertTrue(list[0].runWhenOffline)
        XCTAssertEqual(list[0].cadenceLabel, "Weekdays 8:30")

        let run = try await client.runRoutineNow(auth: auth, routineId: "rt-morning")
        XCTAssertEqual(run.status, "succeeded")
        XCTAssertEqual(run.durationMs, 940)
    }

    func testPluginOAuthCallbackAndExchangeContracts() async throws {
        let cb1 = URL(string: "eigna-bots://oauth/callback?handoff_code=hc_999&provider=google-workspace&account=Work")!
        XCTAssertEqual(
            EignaAPIClient.parsePluginOAuthCallbackURL(cb1),
            .handoff(handoffCode: "hc_999", provider: "google-workspace", account: "Work")
        )
        let cb2 = URL(string: "eigna://plugin-oauth/callback?error=access_denied&provider=gmail")!
        XCTAssertEqual(
            EignaAPIClient.parsePluginOAuthCallbackURL(cb2),
            .error(error: "access_denied", provider: "gmail")
        )

        let exchangeJSON = """
        {
          "provider": "google-workspace",
          "access_token": "ya29.mock",
          "refresh_token": "1//mock",
          "expires_in_secs": 3600,
          "scope": "gmail.readonly calendar.readonly",
          "account_label": "Work",
          "account_email": "alex@acme.example"
        }
        """
        let client = makeMockClient { req in
            XCTAssertEqual(req.url?.path, "/v1/plugins/oauth/google-workspace/exchange")
            return (HTTPURLResponse(url: req.url!, statusCode: 200, httpVersion: nil, headerFields: nil)!, Data(exchangeJSON.utf8))
        }
        let exchanged = try await client.exchangePluginOAuthHandoff(
            auth: EignaAuthCredentials(sessionCookie: "__Host-eigna=tok"),
            provider: "google-workspace",
            handoffCode: "hc_999"
        )
        XCTAssertEqual(exchanged.accountLabel, "Work")
        XCTAssertEqual(exchanged.accountEmail, "alex@acme.example")
    }

    func testModelsSyncSSEAndMCPDecoding() throws {
        let modelsJSON = """
        {
          "data": [
            {"id": "eigna-legal", "name": "EU Legal", "kind": "legal", "version": "v2", "readiness": "warming", "owned_by": "eigna-labs"},
            {"id": "eigna-base", "name": "Eigna Base", "kind": "base", "version": "v3", "readiness": "ready"}
          ]
        }
        """
        let models = try EignaAPIClient.parseModelsResponse(from: Data(modelsJSON.utf8))
        XCTAssertEqual(models.count, 2)
        XCTAssertEqual(models[0].id, "eigna-base")
        XCTAssertEqual(models[0].tier, .base)
        XCTAssertEqual(models[1].status, .warming)

        let syncJSON = #"{"exists":true,"revision":7,"schema_version":"eigna_bots_sync_v1","ciphertext_b64":"RUdTMQ=="}"#
        let sync = try JSONDecoder().decode(BotSyncEnvelope.self, from: Data(syncJSON.utf8))
        XCTAssertTrue(sync.exists)
        XCTAssertEqual(sync.revision, 7)

        let sseDelta = EignaAPIClient.parseSSELine(#"data: {"choices":[{"delta":{"content":"Hello ","reasoning_content":"Plan"}}]}"#)
        XCTAssertEqual(sseDelta?.content, "Hello ")
        XCTAssertEqual(sseDelta?.reasoningContent, "Plan")
        XCTAssertNil(EignaAPIClient.parseSSELine("data: [DONE]"))

        let mcpJSON = """
        {"jsonrpc":"2.0","id":2,"result":{"tools":[{"name":"markets_propose_trade","description":"Propose trade","annotations":{"destructiveHint":true}}]}}
        """
        let tools = EignaAPIClient.parseMCPToolsList(from: Data(mcpJSON.utf8))
        XCTAssertEqual(tools.count, 1)
        XCTAssertTrue(tools[0].destructiveHint)

        // Dynamic Org Brand Theme contrast guarantee
        let brandPalette = EignaPalette.resolve(
            isDark: true,
            brand: BrandThemePalette(primary: "#041914", accent: "#10B981", bg: "#FFFFFF")
        )
        XCTAssertGreaterThanOrEqual(brandPalette.accent.contrastRatio(with: brandPalette.accentInk), 4.5)

        // Markdown table + fenced code parser
        let md = "Intro\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n\n```swift\nlet x = 1\n```"
        let blocks = MarkdownMessageView.parseBlocks(md)
        XCTAssertEqual(blocks.count, 3)
        if case .table(let headers, let rows) = blocks[1] {
            XCTAssertEqual(headers, ["A", "B"])
            XCTAssertEqual(rows, [["1", "2"]])
        } else {
            XCTFail("Expected table block")
        }
    }

    func testPKCESessionCookieAndMultimodalPayload() throws {
        // RFC 7636 known test vector: SHA256("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk")
        let challenge = EignaAPIClient.pkceS256Challenge(verifier: "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk")
        XCTAssertEqual(challenge, "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM")

        let cookie = EignaAPIClient.extractSessionCookie(fromSetCookieHeaders: [
            "other=123; Path=/",
            "__Host-eigna=session_secret_99; Path=/; HttpOnly; Secure; SameSite=Lax",
        ])
        XCTAssertEqual(cookie, "__Host-eigna=session_secret_99")

        let history = [
            ChatMessage(
                role: "user",
                content: "Inspect this screenshot",
                attachments: [ChatImageAttachment(dataUri: "data:image/png;base64,iVBORw0KGgo=", mimeType: "image/png")]
            ),
        ]
        let payloadData = try EignaAPIClient.buildChatCompletionPayload(
            modelId: "eigna-base",
            systemPrompt: "Be concise.",
            history: history,
            reasoningEffort: .high,
            stream: true
        )
        let obj = try XCTUnwrap(JSONSerialization.jsonObject(with: payloadData) as? [String: Any])
        XCTAssertEqual(obj["model"] as? String, "eigna-base")
        XCTAssertEqual(obj["stream"] as? Bool, true)
        let messages = try XCTUnwrap(obj["messages"] as? [[String: Any]])
        XCTAssertEqual(messages.count, 2)
        let userContent = try XCTUnwrap(messages[1]["content"] as? [[String: Any]])
        XCTAssertEqual(userContent.count, 2)
        XCTAssertEqual(userContent[1]["type"] as? String, "image_url")

        let store = InMemorySecretStore()
        try store.set("tok_1", forKey: KeychainKey.sessionCookie.rawValue)
        XCTAssertEqual(store.string(forKey: KeychainKey.sessionCookie.rawValue), "tok_1")
        store.delete(forKey: KeychainKey.sessionCookie.rawValue)
        XCTAssertNil(store.string(forKey: KeychainKey.sessionCookie.rawValue))
    }

    @MainActor
    func testChannelPairingContractDecodingAndCoreImageQRRenderer() throws {
        let raw = """
        {
          "bot_id": "bot-ops-lead",
          "channels": [
            {
              "channel": "whatsapp",
              "status": "awaiting_scan",
              "qr": "2@EignaV0190TestToken,pubkey,1",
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
        """
        let decoded = try JSONDecoder().decode(CloudVMChannelsResponse.self, from: Data(raw.utf8))
        XCTAssertEqual(decoded.botId, "bot-ops-lead")
        XCTAssertEqual(decoded.channels.count, 1)
        XCTAssertEqual(decoded.channels[0].channel, "whatsapp")
        XCTAssertEqual(decoded.channels[0].status, "awaiting_scan")
        XCTAssertEqual(decoded.channels[0].qrVersion, 2)
        XCTAssertEqual(decoded.channels[0].dmPolicy, "pairing")
        XCTAssertEqual(decoded.channels[0].pairingRequests.first?.code, "K7M4P2")

        let actionJSON = try JSONEncoder().encode(
            ChannelActionRequest(action: "approve", code: "K7M4P2")
        )
        let actionObj = try JSONSerialization.jsonObject(with: actionJSON) as? [String: Any]
        XCTAssertEqual(actionObj?["action"] as? String, "approve")
        XCTAssertEqual(actionObj?["code"] as? String, "K7M4P2")

        let qrImage = NativeQRCodeRenderer.renderUIImage(from: "2@EignaV0190TestToken,pubkey,1", scale: 8.0)
        XCTAssertNotNil(qrImage)
        XCTAssertGreaterThan(qrImage?.size.width ?? 0, 100)
        XCTAssertNil(NativeQRCodeRenderer.renderUIImage(from: "   "))

        // Zero WhatsApp Web, TestNet, or legacy Edel Markets MCP labels anywhere in builtinPlugins or presets
        for plugin in AppStore.builtinPlugins {
            XCTAssertFalse(plugin.subtitle.lowercased().contains("whatsapp web"))
            XCTAssertFalse(plugin.name.lowercased().contains("whatsapp web"))
            XCTAssertFalse(plugin.name.lowercased().contains("edel markets mcp"))
            XCTAssertFalse(plugin.subtitle.lowercased().contains("testnet"))
            XCTAssertFalse(plugin.name.lowercased().contains("testnet"))
        }
        XCTAssertTrue(AppStore.builtinPlugins.contains { $0.slug == "edel-markets" && $0.name == "Edel Markets" && $0.category == .finance })
        XCTAssertTrue(AppStore.builtinPlugins.contains { $0.slug == "figma" && $0.name == "Figma" && $0.category == .social && $0.requiresHumanApproval })
        XCTAssertTrue(AppStore.builtinPlugins.contains { $0.slug == "blender" && $0.name == "Blender" && $0.category == .social && $0.requiresHumanApproval })
        XCTAssertTrue(MCPPreset.builtIn.contains { $0.name == "Edel Markets" && $0.endpointUrl == "https://mcp.edel-api.xyz/mcp" })
        XCTAssertTrue(MCPPreset.builtIn.contains { $0.id == "figma-mcp" && $0.endpointUrl == "https://mcp.figma.com/mcp" })
        for preset in MCPPreset.builtIn {
            XCTAssertFalse(preset.name.lowercased().contains("edel markets mcp"))
            XCTAssertFalse(preset.name.lowercased().contains("testnet"))
            XCTAssertFalse(preset.subtitle.lowercased().contains("testnet"))
            XCTAssertFalse(preset.endpointUrl.lowercased().contains("testnet"))
        }
    }

    @MainActor
    func testSubBotsParentTopologyAndAssistantTurnSanitizer() throws {
        let subJson = """
        {
          "id": "subbot-1",
          "name": "ContratoAnalista",
          "role": "Smart Contract Auditor",
          "status": "working",
          "parent_bot_id": "cw-general",
          "pinned": true
        }
        """
        let decodedSub = try JSONDecoder().decode(BotProfile.self, from: Data(subJson.utf8))
        XCTAssertEqual(decodedSub.parentBotId, "cw-general")
        XCTAssertTrue(decodedSub.isSubBot)
        XCTAssertEqual(decodedSub.status, "working")

        let store = AppStore(api: EignaAPIClient(baseURL: "https://api.eigna.ai"), secrets: InMemorySecretStore())
        store.bots = [
            BotProfile(id: "cw-general", name: "Orchestrator Bot", role: "Orchestrator", runtimeMode: .cloud, cloudVMState: "awake", isOrchestrator: true, pinned: true),
            decodedSub,
        ]
        store.normalizeVMTopology()

        XCTAssertEqual(store.topLevelBots.map(\.id), ["cw-general"])
        XCTAssertEqual(store.subBots(for: "cw-general").map(\.id), ["subbot-1"])
        XCTAssertEqual(store.vmOwnerBotId(for: "subbot-1"), "cw-general")
        let normalizedSub = try XCTUnwrap(store.bots.first { $0.id == "subbot-1" })
        XCTAssertFalse(normalizedSub.pinned)
        XCTAssertEqual(normalizedSub.runtimeMode, .cloud)
        XCTAssertEqual(normalizedSub.cloudVMState, "awake")

        let raw = """
        <think>Plan parallel Sub-Bots without inventing findings.</think>
        Launching Sub-Bots on shared VM.
        [SPAWN_BOT: {"name": "ContratoAnalista", "role": "Audit", "instructions": "Inspect [ABI]"}]
        [ASK_BOT: {"to": "AuditorHistorico", "message": "Check audits"}]
        Waiting for real output.<think>Trailing thought
        """
        let sanitized = AssistantTurnSanitizer.sanitize(rawContent: raw, existingReasoning: nil)
        XCTAssertEqual(sanitized.content, "Launching Sub-Bots on shared VM.\n\nWaiting for real output.")
        XCTAssertFalse(sanitized.content.contains("<think"))
        XCTAssertFalse(sanitized.content.contains("[SPAWN_BOT:"))
        XCTAssertTrue(sanitized.reasoningContent?.contains("Plan parallel Sub-Bots") == true)
        XCTAssertTrue(sanitized.reasoningContent?.contains("Trailing thought") == true)
    }

    func testCanvasArtifactParserExtractsCandlesDocumentsAndBuildsChangePrompt() throws {
        let raw = """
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
        """

        let extracted = CanvasArtifactParser.extract(from: raw)
        XCTAssertEqual(extracted.candles.count, 1)
        XCTAssertEqual(extracted.documents.count, 1)
        XCTAssertFalse(extracted.displayText.contains("\"candles\""))
        XCTAssertTrue(extracted.displayText.contains("Live NVDAe 15m tape:"))

        let spec = try XCTUnwrap(extracted.candles.first)
        XCTAssertEqual(spec.symbol, "NVDAe")
        XCTAssertEqual(spec.timeframe, "15m")
        XCTAssertEqual(spec.candles.count, 2)
        XCTAssertEqual(spec.isWithinSpreadGuard, true)
        XCTAssertTrue(spec.hasForecast)

        let prompt = CanvasArtifactParser.buildChangePrompt(
            artifact: .candles(spec),
            selectedCandle: 0,
            selectedLine: nil,
            showBidAsk: true,
            showSpreadGuard: true,
            showForecast: true,
            instruction: "Tighten spread to 1.8%"
        )
        XCTAssertTrue(prompt.contains("NVDAe (15m)"))
        XCTAssertTrue(prompt.contains("Focused candle #1 (09:30)"))
        XCTAssertTrue(prompt.contains("Tighten spread to 1.8%"))
        XCTAssertFalse(prompt.contains("--"))
    }

    func testModelsHardwareTelemetryDecodingWithAndWithoutVramUsed() throws {
        let json = """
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
        """

        let models = try EignaAPIClient.parseModelsResponse(from: Data(json.utf8))
        XCTAssertEqual(models.count, 2)

        let baseHw = try XCTUnwrap(models[0].hardware)
        XCTAssertEqual(baseHw.gpuName, "NVIDIA GB10 (DGX Spark)")
        XCTAssertEqual(baseHw.machineId, "eigna-node-spark-01")
        XCTAssertEqual(baseHw.vramUsedGb, 15.3)
        XCTAssertEqual(baseHw.vramTotalGb, 128.0)
        XCTAssertEqual(baseHw.precisionBadge, "BF16 · 16-bit")
        XCTAssertEqual(baseHw.vramReadout, "15.3 / 128 GB (12%)")

        let codingHw = try XCTUnwrap(models[1].hardware)
        XCTAssertEqual(codingHw.gpuName, "NVIDIA L40S")
        XCTAssertNil(codingHw.vramUsedGb)
        XCTAssertNil(codingHw.vramUsageRatio)
        XCTAssertEqual(codingHw.precisionBadge, "Sub-Quant · 0.85-bit")
        XCTAssertEqual(codingHw.vramReadout, "48 GB capacity")
    }

    func testStartAuthHandoffSendsMobileReturnId() async throws {
        var capturedBody: Data?
        let responseJSON = """
        {
          "object": "auth.handoff",
          "handoff_id": "hnd_mobile_01",
          "status": "pending",
          "authorization_url": "https://app.eigna.ai/auth/handoff?handoff_id=hnd_mobile_01",
          "expires_at": "2026-12-10T14:00:00Z"
        }
        """

        let client = makeMockClient { req in
            XCTAssertEqual(req.url?.path, "/auth/handoffs/start")
            XCTAssertEqual(req.httpMethod, "POST")
            if let body = req.httpBody {
                capturedBody = body
            } else if let stream = req.httpBodyStream {
                stream.open()
                defer { stream.close() }
                var data = Data()
                var buffer = [UInt8](repeating: 0, count: 1024)
                while stream.hasBytesAvailable {
                    let count = stream.read(&buffer, maxLength: buffer.count)
                    if count > 0 { data.append(buffer, count: count) } else { break }
                }
                capturedBody = data
            }
            return (HTTPURLResponse(url: req.url!, statusCode: 201, httpVersion: nil, headerFields: nil)!, Data(responseJSON.utf8))
        }

        let started = try await client.startAuthHandoff(codeChallenge: "test-pkce-challenge")
        XCTAssertEqual(started.handoffId, "hnd_mobile_01")
        let bodyData = try XCTUnwrap(capturedBody)
        let json = try XCTUnwrap(try JSONSerialization.jsonObject(with: bodyData) as? [String: Any])
        XCTAssertEqual(json["return_id"] as? String, "mobile")
        XCTAssertEqual(json["app_id"] as? String, "corpo_web")
        XCTAssertEqual(json["code_challenge"] as? String, "test-pkce-challenge")
        XCTAssertEqual(json["code_challenge_method"] as? String, "S256")
    }

    func testAuthCallbackDeepLinkParsingAndAllFourOAuthProviders() {
        let validURL = URL(string: "eigna://auth/callback?handoff_id=hnd_ios_99")!
        XCTAssertEqual(EignaAPIClient.parseAuthCallbackURL(validURL), .handoff(handoffId: "hnd_ios_99"))

        let altURL = URL(string: "eigna-bots://auth/callback?handoff_id=hnd_alt_42")!
        XCTAssertEqual(EignaAPIClient.parseAuthCallbackURL(altURL), .handoff(handoffId: "hnd_alt_42"))

        let errorURL = URL(string: "eigna://auth/callback?error=access_denied")!
        XCTAssertEqual(EignaAPIClient.parseAuthCallbackURL(errorURL), .error("access_denied"))

        let unrelatedURL = URL(string: "eigna://plugin-oauth/callback?handoff_code=abc&provider=github")!
        XCTAssertNil(EignaAPIClient.parseAuthCallbackURL(unrelatedURL))

        XCTAssertEqual(OAuthProvider.allCases.map(\.rawValue), ["google", "apple", "microsoft", "github"])
        XCTAssertEqual(OAuthProvider.google.buttonTitle, "Continue with Google")
        XCTAssertEqual(OAuthProvider.apple.buttonTitle, "Continue with Apple")
        XCTAssertEqual(OAuthProvider.microsoft.buttonTitle, "Continue with Microsoft")
        XCTAssertEqual(OAuthProvider.github.buttonTitle, "Continue with GitHub")
    }

    func testSessionAccountParsesOrgLogoUrlsAndDefaultsMissingToNil() throws {
        let json = """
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
        """
        let account = try EignaAPIClient.parseSessionAccount(from: Data(json.utf8))
        XCTAssertEqual(account.activeOrgLogoUrl, "https://cdn.eigna.ai/logos/acme-mark.png")
        XCTAssertEqual(account.memberships.count, 2)
        XCTAssertEqual(account.memberships[0].orgLogoUrl, "https://cdn.eigna.ai/logos/acme-mark.png")
        XCTAssertNil(account.memberships[1].orgLogoUrl)
    }

    func testChatLinkExtractorAndTransientErrorHistoryFiltering() throws {
        let md = """
        See [docs](https://docs.eigna.ai/start), [GitHub](http://github.com/EignaLabs), \
        [bad](javascript:alert(1)), [data](data:text/html,hi), and duplicate [docs](https://docs.eigna.ai/start).
        """
        let links = ChatLinkExtractor.extractWebLinks(from: md)
        XCTAssertEqual(links.count, 2)
        XCTAssertEqual(links[0].label, "docs")
        XCTAssertEqual(links[0].url.absoluteString, "https://docs.eigna.ai/start")
        XCTAssertEqual(links[1].label, "GitHub")
        XCTAssertEqual(links[1].url.absoluteString, "http://github.com/EignaLabs")

        let history = [
            ChatMessage(id: "m1", role: "user", content: "Hi", timestamp: "12:00"),
            ChatMessage(id: "m2", role: "assistant", content: "Error: HTTP 403 Forbidden", timestamp: "12:00"),
            ChatMessage(id: "m3", role: "assistant", content: "Error: timeout", timestamp: "12:01"),
            ChatMessage(id: "m4", role: "assistant", content: "Real reply", timestamp: "12:02"),
            ChatMessage(id: "m5", role: "user", content: "Error: why did it fail?", timestamp: "12:03"),
        ]
        let data = try EignaAPIClient.buildChatCompletionPayload(
            modelId: "eigna-base",
            systemPrompt: nil,
            history: history,
            reasoningEffort: .medium,
            stream: false
        )
        let obj = try JSONSerialization.jsonObject(with: data) as? [String: Any]
        let wireMsgs = try XCTUnwrap(obj?["messages"] as? [[String: Any]])
        XCTAssertEqual(wireMsgs.compactMap { $0["content"] as? String }, [
            "Hi",
            "Real reply",
            "Error: why did it fail?",
        ])
    }
}
