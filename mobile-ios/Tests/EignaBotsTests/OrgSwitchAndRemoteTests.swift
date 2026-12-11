import XCTest
@testable import EignaBots

final class OrgSwitchAndRemoteTests: XCTestCase {
    func testSwitchOrgRequestSetsOriginProtocolExplicitCookieAndDisablesCookieJar() throws {
        let client = EignaAPIClient(baseURL: "https://api.eigna.ai")
        let creds = EignaAuthCredentials(sessionCookie: "__Host-eigna=tok_org_a")
        let req = try client.buildSwitchOrgRequest(auth: creds, orgSlug: "edel-labs")

        XCTAssertEqual(req.httpMethod, "POST")
        XCTAssertEqual(req.url?.absoluteString, "https://api.eigna.ai/auth/switch-org")
        XCTAssertFalse(req.httpShouldHandleCookies, "URLSession must never override explicit Cookie header with stale HTTPCookieStorage")
        XCTAssertEqual(req.value(forHTTPHeaderField: "Origin"), "https://app.eigna.ai")
        XCTAssertEqual(req.value(forHTTPHeaderField: "X-Eigna-Protocol"), "eigna/1")
        XCTAssertEqual(req.value(forHTTPHeaderField: "Cookie"), "__Host-eigna=tok_org_a")
    }

    @MainActor
    func testPersistSessionPreservesCookieMembershipsAndPersonalBotsAcrossOrgSwitch() {
        let secrets = InMemorySecretStore()
        let store = AppStore(secrets: secrets, launchArguments: [])

        let mA = EignaMembership(orgId: "org-a", orgSlug: "eigna", orgDisplayName: "Eigna", role: "owner")
        let mB = EignaMembership(orgId: "org-b", orgSlug: "edel", orgDisplayName: "Edel", role: "admin")
        let acctA = EignaAccount(
            userId: "u1",
            email: "alex@acme.example",
            name: "Omar",
            role: "owner",
            orgId: "org-a",
            orgSlug: "eigna",
            orgName: "Eigna",
            approved: true,
            memberships: [mA, mB]
        )
        store.persistSession(account: acctA, cookie: "__Host-eigna=cookie_a")
        store.bots.append(BotProfile(id: "bot-quant", name: "Quant Bot", role: "Markets"))

        // Partial org-switch response omits memberships and omits Set-Cookie -> keep existing cookie & memberships & Bots!
        let partialAcctB = EignaAccount(
            userId: "u1",
            email: "alex@acme.example",
            name: "Omar",
            role: "admin",
            orgId: "org-b",
            orgSlug: "edel",
            orgName: "Edel",
            approved: true,
            memberships: []
        )
        store.persistSession(account: partialAcctB, cookie: nil)

        XCTAssertEqual(store.sessionCookie, "__Host-eigna=cookie_a")
        XCTAssertEqual(store.account?.orgId, "org-b")
        XCTAssertEqual(store.account?.memberships.count, 2)
        XCTAssertTrue(store.bots.contains(where: { $0.id == "bot-quant" }), "Personal Bots must never be wiped on org switch")

        // Rotating Set-Cookie updates cleanly
        store.persistSession(account: partialAcctB, cookie: "__Host-eigna=cookie_b")
        XCTAssertEqual(store.sessionCookie, "__Host-eigna=cookie_b")
    }

    @MainActor
    func testBotSyncCryptoRoundTripsAcrossOrgSwitchesAndMergesPersonalBots() throws {
        let payload: [String: Any] = [
            "schemaVersion": "eigna_bots_sync_v1",
            "coworkers": [
                ["id": "cw-general", "name": "Orchestrator Bot", "role": "Router", "isOrchestrator": true, "pinned": true],
                ["id": "bot-alpha", "name": "Alpha Researcher", "role": "Deep research", "modelId": "eigna-edel-mm-ncm-v1"],
            ],
            "groups": [],
            "deletedBotIds": [],
            "deletedGroupIds": [],
        ]
        let jsonData = try JSONSerialization.data(withJSONObject: payload)
        let sealed = try XCTUnwrap(BotSyncCrypto.sealRaw(orgId: "org-a", email: "alex@acme.example", plaintext: jsonData))

        // Decrypt while active org is org-b using membership fallback org-a
        let opened = try XCTUnwrap(BotSyncCrypto.openSnapshot(
            primaryOrgId: "org-b",
            fallbackOrgIds: ["org-a", "org-c"],
            email: "Alex@Acme.Example",
            ciphertextB64: sealed
        ))
        XCTAssertEqual(opened.bots.count, 2)
        XCTAssertTrue(opened.bots.contains(where: { $0.id == "bot-alpha" }))

        let store = AppStore(secrets: InMemorySecretStore(), launchArguments: [])
        store.mergeSyncedPersonalBots(opened)
        XCTAssertTrue(store.bots.contains(where: { $0.id == "bot-alpha" }))
    }

    func testRemoteComputerHostPortParsingAndNcmModelDetector() {
        let parsed = RemoteComputerClient.parseHostPort("100.64.0.10:17945")
        XCTAssertEqual(parsed?.host, "100.64.0.10")
        XCTAssertEqual(parsed?.port, 17945)
        XCTAssertNil(RemoteComputerClient.parseHostPort("invalid-no-port"))

        let ncmById = EignaModelItem(id: "eigna-edel-mm-ncm-v1", name: "Edel Specialist", kind: "finance", status: .ready, version: "v1", tier: .company)
        let ncmByVer = EignaModelItem(id: "eigna-edel-v1", name: "Edel", kind: "finance", status: .ready, version: "v1-ncm-wsp-timesfm25", tier: .company)
        let standard = EignaModelItem(id: "eigna-base", name: "Eigna Base", kind: "base", status: .ready, version: "v1", tier: .base)

        XCTAssertTrue(ncmById.isNcmModel)
        XCTAssertTrue(ncmByVer.isNcmModel)
        XCTAssertFalse(standard.isNcmModel)
    }

    @MainActor
    func testEphemeralOrchestratorVisibilityRule() {
        let store = AppStore(secrets: InMemorySecretStore(), launchArguments: [])
        // Fresh store has only Orchestrator -> visible.
        XCTAssertFalse(store.hasCustomUserBots)
        XCTAssertTrue(store.isOrchestratorVisibleInSidebar)

        // Creating a user Bot hides Orchestrator automatically.
        store.createBot(name: "Coding Bot", role: "Engineer", modelId: "eigna-base", runtimeMode: .cloud, voiceId: "alloy")
        XCTAssertTrue(store.hasCustomUserBots)
        XCTAssertFalse(store.isOrchestratorVisibleInSidebar)

        // Activating ephemeral creation session shows Orchestrator again.
        store.orchestratorSessionActive = true
        XCTAssertTrue(store.isOrchestratorVisibleInSidebar)

        // Creating another Bot resets the ephemeral session and hides Orchestrator again.
        store.createBot(name: "Ops Bot", role: "Operations", modelId: "eigna-base", runtimeMode: .cloud, voiceId: "alloy")
        XCTAssertFalse(store.orchestratorSessionActive)
        XCTAssertFalse(store.isOrchestratorVisibleInSidebar)
    }
}
