package dev.kumo.mobile

import dev.kumo.mobile.core.GgufStatus
import dev.kumo.mobile.core.LlmBackendMode
import dev.kumo.mobile.core.MobileSettings
import dev.kumo.mobile.core.ProposalDto
import dev.kumo.mobile.core.UserWeights
import dev.kumo.mobile.llm.ModelFormat
import dev.kumo.mobile.llm.RECOMMENDED_MODELS
import dev.kumo.mobile.ui.KumoUiState
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ModelsAndCatalogTest {
    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
    }

    @Test
    fun mobileSettingsRoundTripsCleanly() {
        val original = MobileSettings(
            backendUrl = "http://100.64.0.10:47821",
            llmMode = LlmBackendMode.LITE_RT_LM,
            liteRtModelPath = "/data/local/gemma-4-E2B-it.litertlm",
            liteRtUseGpu = true,
            ggufModelPath = "/data/local/gemma-4-E2B-it-Q4_K_M.gguf",
            remoteBaseUrl = "http://100.64.0.10:28477/v1",
            remoteModel = "gemma4-26b",
        )
        val encoded = json.encodeToString(original)
        val decoded = json.decodeFromString<MobileSettings>(encoded)
        assertEquals(original, decoded)
    }

    @Test
    fun decodesRustTaskProposalEnvelope() {
        val raw = """
            {
              "kind": "task",
              "proposal_id": 7,
              "task": {
                "id": 0,
                "user_id": 1,
                "title": "Review PR",
                "description": "",
                "category": "Dev",
                "deadline": "2026-12-28T18:00:00-05:00",
                "enjoyment": 7,
                "priority": 8,
                "work_time_hours": 1.5,
                "finished": false
              }
            }
        """.trimIndent()
        val parsed = json.decodeFromString<ProposalDto>(raw)
        assertEquals("task", parsed.kind)
        assertEquals(7L, parsed.proposalId)
        assertNotNull(parsed.task)
        assertEquals("Review PR", parsed.task?.title)
        assertEquals(1.5, parsed.task?.workTimeHours ?: 0.0, 0.001)
    }

    @Test
    fun recommendedModelsIncludesGemma4E2BAndE4BForBothEngines() {
        assertTrue(RECOMMENDED_MODELS.any { it.format == ModelFormat.LITERT_LM && it.fileName.contains("E2B") })
        assertTrue(RECOMMENDED_MODELS.any { it.format == ModelFormat.LITERT_LM && it.fileName.contains("E4B") })
        assertTrue(RECOMMENDED_MODELS.any { it.format == ModelFormat.GGUF && it.fileName.contains("E2B") })
        assertTrue(RECOMMENDED_MODELS.any { it.format == ModelFormat.GGUF && it.fileName.contains("E4B") })
    }

    @Test
    fun activeEngineLabelReflectsModeAndAcceleration() {
        val liteState = KumoUiState(
            settings = MobileSettings(llmMode = LlmBackendMode.LITE_RT_LM, liteRtUseGpu = true)
        )
        assertTrue(liteState.activeEngineLabel().contains("LiteRT-LM"))

        val ggufState = KumoUiState(
            settings = MobileSettings(llmMode = LlmBackendMode.EMBEDDED_GGUF),
            ggufStatus = GgufStatus(compiledWithGguf = true, compiledWithVulkan = true, loaded = true),
        )
        assertEquals("Rust GGUF · Vulkan", ggufState.activeEngineLabel())

        val defaults = UserWeights()
        assertEquals(168.0, defaults.deadlineCap, 0.001)
    }
}
