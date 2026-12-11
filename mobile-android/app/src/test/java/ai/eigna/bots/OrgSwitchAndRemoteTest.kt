package ai.eigna.bots

import ai.eigna.bots.core.BotSyncCrypto
import ai.eigna.bots.core.EignaApiClient
import ai.eigna.bots.core.EignaModelItem
import ai.eigna.bots.core.RemoteComputerClient
import okhttp3.CookieJar
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class OrgSwitchAndRemoteTest {
    @Test
    fun switchOrgRequest_setsOriginProtocolExplicitCookieAndDisablesCookieJar() {
        val client = EignaApiClient(baseUrl = "https://api.eigna.ai")
        val req = client.buildSwitchOrgRequest("__Host-eigna=tok_org_a", "edel-labs")

        assertEquals("POST", req.method)
        assertEquals("https://api.eigna.ai/auth/switch-org", req.url.toString())
        assertEquals("https://app.eigna.ai", req.header("Origin"))
        assertEquals("eigna/1", req.header("X-Eigna-Protocol"))
        assertEquals("__Host-eigna=tok_org_a", req.header("Cookie"))
        assertEquals(CookieJar.NO_COOKIES, EignaApiClient.defaultOkHttpClient().cookieJar)
    }

    @Test
    fun botSyncCrypto_roundTripsAcrossOrgSwitches() {
        val json = """
            {
              "schemaVersion": "eigna_bots_sync_v1",
              "coworkers": [
                {"id": "cw-general", "name": "Orchestrator Bot", "role": "Router", "isOrchestrator": true, "pinned": true},
                {"id": "bot-alpha", "name": "Alpha Researcher", "role": "Markets", "modelId": "eigna-edel-mm-ncm-v1"}
              ],
              "deletedBotIds": []
            }
        """.trimIndent()
        val sealed = BotSyncCrypto.sealRaw("org-a", "alex@acme.example", json.toByteArray(Charsets.UTF_8))
        assertNotNull(sealed)

        val opened = BotSyncCrypto.openSnapshot(
            primaryOrgId = "org-b",
            fallbackOrgIds = listOf("org-a", "org-c"),
            email = "Alex@Acme.Example",
            ciphertextB64 = sealed!!,
        )
        assertNotNull(opened)
        assertEquals(2, opened!!.bots.size)
        assertTrue(opened.bots.any { it.id == "bot-alpha" })
    }

    @Test
    fun remoteComputerHostPortParsing_andNcmModelDetector() {
        val parsed = RemoteComputerClient.parseHostPort("100.64.0.10:17945")
        assertEquals("100.64.0.10" to 17945, parsed)
        assertNull(RemoteComputerClient.parseHostPort("missing-port"))

        val ncmById = EignaModelItem(id = "eigna-edel-mm-ncm-v1", name = "Edel Specialist", kind = "finance", version = "v1", tier = "company")
        val ncmByVer = EignaModelItem(id = "eigna-edel-v1", name = "Edel", kind = "finance", version = "v1-ncm-wsp-timesfm25", tier = "company")
        val standard = EignaModelItem(id = "eigna-base", name = "Eigna Base", kind = "base", version = "v1", tier = "base")

        assertTrue(ncmById.isNcmModel)
        assertTrue(ncmByVer.isNcmModel)
        assertFalse(standard.isNcmModel)
    }

    @Test
    fun ephemeralOrchestratorVisibilityRule() {
        val orchOnly = ai.eigna.bots.core.EignaUiState(
            bots = listOf(
                ai.eigna.bots.core.BotProfile(
                    id = "cw-general",
                    name = "Orchestrator Bot",
                    role = "Workspace Orchestrator",
                    isOrchestrator = true,
                ),
            ),
        )
        assertFalse(orchOnly.hasCustomUserBots)
        assertTrue(orchOnly.isOrchestratorVisibleInSidebar)

        val withUserBot = orchOnly.copy(
            bots = orchOnly.bots + ai.eigna.bots.core.BotProfile(
                id = "bot-coding",
                name = "Coding Bot",
                role = "Engineer",
                isOrchestrator = false,
            ),
        )
        assertTrue(withUserBot.hasCustomUserBots)
        assertFalse(withUserBot.isOrchestratorVisibleInSidebar)

        val creatingSession = withUserBot.copy(orchestratorSessionActive = true)
        assertTrue(creatingSession.isOrchestratorVisibleInSidebar)
    }
}
