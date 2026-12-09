package ai.eigna.bots

import ai.eigna.bots.core.OnePasswordRef
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class OnePasswordRefTest {

    @Test
    fun parse_acceptsThreeAndFourSegmentOpReferences() {
        val three = OnePasswordRef.parse("op://Engineering/Stripe Production/api_key")
        assertNotNull(three)
        assertEquals("Engineering", three!!.vault)
        assertEquals("Stripe Production", three.item)
        assertNull(three.section)
        assertEquals("api_key", three.field)
        assertEquals("op://Engineering/Stripe Production/api_key", three.canonicalUri)

        val four = OnePasswordRef.parse("op://Finance/Bank/Credentials/client_secret")
        assertNotNull(four)
        assertEquals("Credentials", four!!.section)
        assertEquals("client_secret", four.field)
    }

    @Test
    fun parse_rejectsTraversalAndMalformedUris() {
        assertNull(OnePasswordRef.parse("https://example.com/secret"))
        assertNull(OnePasswordRef.parse("op://Vault/OnlyTwo"))
        assertNull(OnePasswordRef.parse("op://Vault/../Secret/field"))
        assertNull(OnePasswordRef.parse("op://Vault/Item/field?raw=true"))
        assertNull(OnePasswordRef.parse("op://Vault/Item/a/b/c"))
        assertFalse(OnePasswordRef.isValid("op://"))
    }

    @Test
    fun redactSecrets_scrubsTokensAndKnownSecretsWhilePreservingOpReferences() {
        val rawOutput = """
            Using pointer op://Production/Stripe/secret_key
            Accidental key: sk_live_1234567890abcdef1234
            GitHub: ghp_ABCDEFGHIJKLMNOPQRSTUVWXYZ1234
            Slack: xoxb-1234567890-1234567890-abcdef123456
            Header: Authorization: Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.payload.sig
            Custom vault value: super_secret_custom_value_999
        """.trimIndent()

        val scrubbed = OnePasswordRef.redactSecrets(
            output = rawOutput,
            knownRawSecrets = listOf("super_secret_custom_value_999"),
        )

        assertTrue(scrubbed.contains("op://Production/Stripe/secret_key"))
        assertFalse(scrubbed.contains("sk_live_1234567890abcdef1234"))
        assertFalse(scrubbed.contains("ghp_ABCDEFGHIJKLMNOPQRSTUVWXYZ1234"))
        assertFalse(scrubbed.contains("xoxb-1234567890-1234567890-abcdef123456"))
        assertFalse(scrubbed.contains("eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9"))
        assertFalse(scrubbed.contains("super_secret_custom_value_999"))
        assertTrue(scrubbed.contains("[REDACTED_SECRET]"))
    }

    @Test
    fun extractMetadataReferences_discoversUniqueOpPointersFromText() {
        val text = "Read op://Ops/GitHub/token and op://Ops/Slack/bot_token plus op://Ops/GitHub/token again."
        val refs = OnePasswordRef.extractMetadataReferences(text)
        assertEquals(2, refs.size)
        assertEquals("op://Ops/GitHub/token", refs[0].canonicalUri)
        assertEquals("op://Ops/Slack/bot_token", refs[1].canonicalUri)
    }
}
