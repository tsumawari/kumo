package dev.kumo.mobile.llm

import dev.kumo.mobile.core.AgentTurnResponse
import dev.kumo.mobile.core.ChatTurnDto
import dev.kumo.mobile.core.KumoEvent
import dev.kumo.mobile.core.KumoRepository
import dev.kumo.mobile.core.KumoTask
import dev.kumo.mobile.core.LlmBackendMode
import dev.kumo.mobile.core.MobileSettings
import dev.kumo.mobile.core.ProposalDto

/**
 * Unified mobile LLM orchestrator routing turns across:
 * 1) Google LiteRT-LM (`.litertlm`, Gemma 4 E2B / E4B GPU/CPU) — backed by Rust `kumo-core` tools!
 * 2) Embedded Rust `llama-cpp-2` (`.gguf` Q4_K_M) — executed in Rust `kumo-core`.
 * 3) Remote OpenAI / Basalt server — executed in Rust `kumo-core`.
 */
class MobileLlmOrchestrator(
    private val repo: KumoRepository,
    val liteRtEngine: LiteRtLmEngine,
) {
    suspend fun runChatTurn(
        settings: MobileSettings,
        userId: Long,
        history: List<ChatTurnDto>,
        tasks: List<KumoTask>,
        events: List<KumoEvent>,
        attachedPdfs: List<String>,
        onDelta: (String) -> Unit,
    ): Result<AgentTurnResponse> {
        return when (settings.llmMode) {
            LlmBackendMode.LITE_RT_LM -> runLiteRtTurn(
                settings = settings,
                userId = userId,
                history = history,
                tasks = tasks,
                events = events,
                attachedPdfs = attachedPdfs,
                onDelta = onDelta,
            )
            LlmBackendMode.EMBEDDED_GGUF,
            LlmBackendMode.REMOTE_OPEN_AI -> repo.runRustChatTurn(
                settings = settings,
                userId = userId,
                history = history,
                tasks = tasks,
                events = events,
                attachedPdfs = attachedPdfs,
                onDelta = onDelta,
            )
        }
    }

    private suspend fun runLiteRtTurn(
        settings: MobileSettings,
        userId: Long,
        history: List<ChatTurnDto>,
        tasks: List<KumoTask>,
        events: List<KumoEvent>,
        attachedPdfs: List<String>,
        onDelta: (String) -> Unit,
    ): Result<AgentTurnResponse> {
        liteRtEngine.ensureLoaded(
            modelPath = settings.liteRtModelPath,
            useGpu = settings.liteRtUseGpu,
            maxNumTokens = settings.profile.maxTokens.coerceIn(1024, 8192),
        ).getOrElse { return Result.failure(it) }

        val promptPayload = repo.buildSystemPrompt(
            profile = settings.profile,
            tasks = tasks,
            events = events,
            attachedPdfs = attachedPdfs,
            includeTextToolInstructions = true,
        ).getOrElse { return Result.failure(it) }

        val transcript = StringBuilder()
        for (turn in history) {
            val roleLabel = if (turn.role == "user") "User" else "Assistant"
            transcript.append("$roleLabel: ${turn.content.orEmpty()}\n")
        }

        val proposals = mutableListOf<ProposalDto>()
        val toolTrace = mutableListOf<String>()
        var finalReply = ""

        repeat(4) { round ->
            val streamed = StringBuilder()
            val raw = liteRtEngine.generateTurn(
                systemPrompt = promptPayload.systemPrompt,
                promptText = transcript.toString(),
                onDelta = { delta ->
                    streamed.append(delta)
                    // Avoid leaking raw <tool_call> tags while streaming
                    if (!streamed.contains("<tool_call>")) {
                        onDelta(delta)
                    }
                },
            ).getOrElse { return Result.failure(it) }

            val parsed = repo.parseInlineTools(raw).getOrElse { return Result.failure(it) }
            if (parsed.toolCalls.isEmpty()) {
                finalReply = parsed.visibleText.ifBlank { raw.trim() }
                if (streamed.contains("<tool_call>") && finalReply.isNotEmpty()) {
                    onDelta(finalReply)
                }
                return Result.success(AgentTurnResponse(finalReply, proposals, toolTrace))
            }

            transcript.append("Assistant: $raw\n")
            for (tc in parsed.toolCalls) {
                toolTrace.add(tc.function.name)
                val outcome = repo.executeTool(
                    backendUrl = settings.backendUrl,
                    userId = userId,
                    toolName = tc.function.name,
                    argumentsJson = tc.function.arguments,
                    gmail = settings.gmail,
                ).getOrElse { return Result.failure(it) }

                outcome.proposal?.let { proposals.add(it) }
                transcript.append("Tool[${tc.function.name}]: ${outcome.outputJson}\n")
            }

            if (round == 3) {
                finalReply = parsed.visibleText.ifBlank { "Queued your request in the Pending Queue." }
            }
        }

        return Result.success(AgentTurnResponse(finalReply, proposals, toolTrace))
    }
}
