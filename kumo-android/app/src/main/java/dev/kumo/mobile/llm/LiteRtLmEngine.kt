package dev.kumo.mobile.llm

import com.google.ai.edge.litertlm.Backend
import com.google.ai.edge.litertlm.Contents
import com.google.ai.edge.litertlm.Conversation
import com.google.ai.edge.litertlm.ConversationConfig
import com.google.ai.edge.litertlm.Engine
import com.google.ai.edge.litertlm.EngineConfig
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.io.File

/**
 * On-device Google AI Edge LiteRT-LM wrapper optimized for Gemma 4 E2B / E4B (`.litertlm`).
 * Keeps a single initialized [Engine] alive across turns and falls back gracefully from GPU to CPU
 * if the device lacks OpenCL/Vulkan GPU delegate support.
 */
class LiteRtLmEngine {
    private val mutex = Mutex()
    private var engine: Engine? = null
    private var loadedModelPath: String = ""
    private var loadedUseGpu: Boolean = true
    private var activeBackendLabel: String = "Not loaded"

    fun statusLabel(): String = activeBackendLabel

    fun isLoaded(): Boolean = engine != null

    suspend fun ensureLoaded(
        modelPath: String,
        useGpu: Boolean,
        maxNumTokens: Int = 4096,
    ): Result<String> = withContext(Dispatchers.IO) {
        mutex.withLock {
            if (modelPath.isBlank()) {
                return@withLock Result.failure(
                    IllegalStateException("No .litertlm model selected. Pick or download Gemma 4 E2B/E4B in Settings.")
                )
            }
            val file = File(modelPath)
            if (!file.exists()) {
                return@withLock Result.failure(
                    IllegalStateException("LiteRT-LM model file not found: $modelPath")
                )
            }
            if (engine != null && loadedModelPath == modelPath && loadedUseGpu == useGpu) {
                return@withLock Result.success(activeBackendLabel)
            }

            closeInternal()

            val primaryBackend = if (useGpu) Backend.GPU() else Backend.CPU()
            val primaryResult = runCatching {
                val cfg = EngineConfig(
                    modelPath = modelPath,
                    backend = primaryBackend,
                    maxNumTokens = maxNumTokens,
                )
                Engine(cfg).also { it.initialize() }
            }

            if (primaryResult.isSuccess) {
                engine = primaryResult.getOrThrow()
                loadedModelPath = modelPath
                loadedUseGpu = useGpu
                activeBackendLabel = if (useGpu) "LiteRT-LM · GPU" else "LiteRT-LM · CPU"
                return@withLock Result.success(activeBackendLabel)
            }

            // Automatic fallback from GPU -> CPU on devices with unsupported GPU drivers
            if (useGpu) {
                val cpuResult = runCatching {
                    val cfg = EngineConfig(
                        modelPath = modelPath,
                        backend = Backend.CPU(),
                        maxNumTokens = maxNumTokens,
                    )
                    Engine(cfg).also { it.initialize() }
                }
                if (cpuResult.isSuccess) {
                    engine = cpuResult.getOrThrow()
                    loadedModelPath = modelPath
                    loadedUseGpu = false
                    activeBackendLabel = "LiteRT-LM · CPU (fallback)"
                    return@withLock Result.success(activeBackendLabel)
                }
            }

            activeBackendLabel = "LiteRT-LM · Error"
            Result.failure(
                primaryResult.exceptionOrNull()
                    ?: IllegalStateException("Failed to initialize LiteRT-LM engine")
            )
        }
    }

    /**
     * Generates a single model turn using the initialized LiteRT-LM engine, streaming tokens to [onDelta].
     */
    suspend fun generateTurn(
        systemPrompt: String,
        promptText: String,
        onDelta: (String) -> Unit,
    ): Result<String> = withContext(Dispatchers.IO) {
        mutex.withLock {
            val active = engine
                ?: return@withLock Result.failure(IllegalStateException("LiteRT-LM engine not loaded"))
            runCatching {
                val convConfig = ConversationConfig(
                    systemInstruction = Contents.of(systemPrompt)
                )
                val full = StringBuilder()
                val conversation: Conversation = active.createConversation(convConfig)
                conversation.use { conv ->
                    conv.sendMessageStream(promptText).collect { chunk ->
                        val piece = chunk.toString()
                        if (piece.isNotEmpty()) {
                            full.append(piece)
                            onDelta(piece)
                        }
                    }
                }
                full.toString()
            }
        }
    }

    suspend fun unload() = withContext(Dispatchers.IO) {
        mutex.withLock {
            closeInternal()
        }
    }

    private fun closeInternal() {
        runCatching { engine?.close() }
        engine = null
        loadedModelPath = ""
        activeBackendLabel = "Not loaded"
    }
}
