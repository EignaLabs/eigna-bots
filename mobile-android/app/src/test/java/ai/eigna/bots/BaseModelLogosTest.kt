package ai.eigna.bots

import ai.eigna.bots.core.BaseModelFamily
import ai.eigna.bots.core.EignaApiClient
import ai.eigna.bots.core.EignaModelItem
import org.junit.Assert.assertEquals
import org.junit.Test

class BaseModelLogosTest {
    @Test
    fun parseModelsJsonExtractsTopLevelHardwareAndInferredBaseModels() {
        val raw = """
            {
              "data": [
                {
                  "id": "eigna-edel-mm-ncm-v1",
                  "name": "Edel Multimodal NCM",
                  "kind": "finance",
                  "version": "v1-ncm-wsp-timesfm25",
                  "status": "ready",
                  "base_models": ["Gemma-4-E4B", "TimesFM-2.5", "gemma-4-e4b"]
                },
                {
                  "id": "eigna-coding-v2",
                  "name": "Coding Specialist",
                  "kind": "coding",
                  "version": "v2",
                  "status": "ready",
                  "hardware": {
                    "gpu_name": "NVIDIA H200",
                    "machine_id": "node-1",
                    "vram_used_gb": 22.0,
                    "vram_total_gb": 141.0,
                    "precision": "BF16",
                    "bits_per_weight": 16.0,
                    "quantization": "bf16",
                    "base_models": ["Qwen4-35B-A3B"]
                  }
                },
                {
                  "id": "eigna-legacy-qwen4",
                  "name": "Legacy Qwen4",
                  "kind": "general",
                  "version": "v1-timesfm25",
                  "status": "ready"
                }
              ]
            }
        """.trimIndent()

        val models = EignaApiClient.parseModelsJson(raw)
        assertEquals(3, models.size)

        val edel = models.first { it.id == "eigna-edel-mm-ncm-v1" }
        assertEquals(listOf("Gemma-4-E4B", "TimesFM-2.5"), edel.resolvedBaseModels)

        val coding = models.first { it.id == "eigna-coding-v2" }
        assertEquals(listOf("Qwen4-35B-A3B"), coding.resolvedBaseModels)

        val legacy = models.first { it.id == "eigna-legacy-qwen4" }
        assertEquals(listOf("TimesFM-2.5", "Qwen4-35B-A3B"), legacy.resolvedBaseModels)
    }

    @Test
    fun fallbackInferenceAndFamilyMapping() {
        val cases = listOf(
            Triple("eigna-gemma4-timesfm25", "v1", listOf("Gemma-4", "TimesFM-2.5")),
            Triple("eigna-deepseek-coder", "v1", listOf("DeepSeek")),
            Triple("eigna-kimi-analyst", "v1", listOf("Kimi")),
            Triple("eigna-ergo-v1", "v1", listOf("Ergo")),
            Triple("eigna-glm-v1", "v1", listOf("GLM")),
            Triple("eigna-muse-v1", "v1", listOf("Muse")),
            Triple("eigna-legal-v1", "v1.4", emptyList()),
        )
        for ((id, version, expected) in cases) {
            val item = EignaModelItem(id = id, name = id, version = version)
            assertEquals("Failed inference for $id", expected, item.resolvedBaseModels)
        }

        assertEquals(BaseModelFamily.QWEN, BaseModelFamily.fromBaseModelName("Qwen4-35B-A3B"))
        assertEquals(BaseModelFamily.GEMMA, BaseModelFamily.fromBaseModelName("Gemma-4-E4B"))
        assertEquals(BaseModelFamily.TIMESFM, BaseModelFamily.fromBaseModelName("TimesFM-2.5"))
        assertEquals(BaseModelFamily.DEEPSEEK, BaseModelFamily.fromBaseModelName("DeepSeek-V3"))
        assertEquals(BaseModelFamily.KIMI, BaseModelFamily.fromBaseModelName("Kimi-K2"))
        assertEquals(BaseModelFamily.ERGO, BaseModelFamily.fromBaseModelName("Ergo-2"))
        assertEquals(BaseModelFamily.GLM, BaseModelFamily.fromBaseModelName("GLM-4.5"))
        assertEquals(BaseModelFamily.MUSE, BaseModelFamily.fromBaseModelName("Muse-1"))
        assertEquals(BaseModelFamily.GENERIC, BaseModelFamily.fromBaseModelName("Custom-Unknown"))
    }
}
