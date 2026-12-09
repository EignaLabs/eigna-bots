package ai.eigna.bots.core

/**
 * Pure 1Password `op://<vault>/<item>/<field>` (or `op://<vault>/<item>/<section>/<field>`)
 * reference parser, validator, metadata-only descriptor extractor, and secret redactor.
 *
 * Raw secret values MUST NEVER be printed into chat transcripts, UI logs, or diagnostics.
 */
data class OnePasswordReference(
    val raw: String,
    val vault: String,
    val item: String,
    val section: String?,
    val field: String,
) {
    val canonicalUri: String = if (section != null) {
        "op://$vault/$item/$section/$field"
    } else {
        "op://$vault/$item/$field"
    }

    /** Metadata-only display summary containing zero secret material. */
    val metadataSummary: String = if (section != null) {
        "Vault: $vault · Item: $item · $section/$field"
    } else {
        "Vault: $vault · Item: $item · Field: $field"
    }
}

object OnePasswordRef {
    private val SEGMENT_REGEX = Regex("^[A-Za-z0-9][A-Za-z0-9 ._:@-]{0,127}$")
    private val OP_URI_IN_TEXT_REGEX = Regex("op://[A-Za-z0-9._:@/-]+")

    // Common raw secret token patterns scrubbed from logs/chat output
    private val SECRET_PATTERNS: List<Regex> = listOf(
        Regex("\\bsk_(?:live|test)_[A-Za-z0-9]{12,}\\b"),
        Regex("\\brk_(?:live|test)_[A-Za-z0-9]{12,}\\b"),
        Regex("\\bgh[pousr]_[A-Za-z0-9]{20,}\\b"),
        Regex("\\bgithub_pat_[A-Za-z0-9_]{20,}\\b"),
        Regex("\\bxox[baprs]-[A-Za-z0-9-]{16,}\\b"),
        Regex("\\blin_api_[A-Za-z0-9]{16,}\\b"),
        Regex("\\bops_[A-Za-z0-9+/=_-]{20,}\\b"),
        Regex("\\beigna_pq1_[A-Za-z0-9._-]{12,}\\b"),
        Regex("(?i)(authorization\\s*:\\s*bearer\\s+)[A-Za-z0-9._~+/=-]{12,}"),
        Regex("(?i)((?:api[_-]?key|token|secret|password)\\s*[=:]\\s*['\"]?)([^\\s'\"]{10,})"),
    )

    fun parse(rawInput: String): OnePasswordReference? {
        val trimmed = rawInput.trim()
        if (!trimmed.startsWith("op://")) return null
        if (trimmed.contains("..") || trimmed.contains('\n') || trimmed.contains('\r') || trimmed.contains('\u0000')) {
            return null
        }
        val body = trimmed.removePrefix("op://")
        if (body.isEmpty() || body.contains('?') || body.contains('#') || body.contains('\\')) {
            return null
        }
        val parts = body.split('/')
        if (parts.size != 3 && parts.size != 4) return null
        if (parts.any { it.isBlank() || it == "." || it == ".." || !SEGMENT_REGEX.matches(it) }) {
            return null
        }
        return if (parts.size == 3) {
            OnePasswordReference(
                raw = trimmed,
                vault = parts[0],
                item = parts[1],
                section = null,
                field = parts[2],
            )
        } else {
            OnePasswordReference(
                raw = trimmed,
                vault = parts[0],
                item = parts[1],
                section = parts[2],
                field = parts[3],
            )
        }
    }

    fun isValid(rawInput: String): Boolean = parse(rawInput) != null

    /**
     * Extracts all valid `op://` references from freeform text for metadata-only discovery.
     */
    fun extractMetadataReferences(text: String): List<OnePasswordReference> =
        OP_URI_IN_TEXT_REGEX.findAll(text)
            .mapNotNull { parse(it.value) }
            .distinctBy { it.canonicalUri }
            .toList()

    /**
     * Redacts any known raw secret values and high-confidence credential tokens from chat/log output,
     * preserving safe `op://vault/item/field` pointers untouched.
     */
    fun redactSecrets(output: String, knownRawSecrets: Collection<String> = emptyList()): String {
        if (output.isEmpty()) return output
        var scrubbed = output
        for (secret in knownRawSecrets) {
            val clean = secret.trim()
            if (clean.length >= 6) {
                scrubbed = scrubbed.replace(clean, "[REDACTED_SECRET]")
            }
        }
        for (pattern in SECRET_PATTERNS) {
            scrubbed = pattern.replace(scrubbed) { match ->
                if (match.groups.size >= 3 && match.groups[1] != null) {
                    "${match.groups[1]!!.value}[REDACTED_SECRET]"
                } else {
                    "[REDACTED_SECRET]"
                }
            }
        }
        return scrubbed
    }
}
