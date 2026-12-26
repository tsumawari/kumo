package dev.kumo.mobile.core

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

class KumoRepository {
    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        explicitNulls = false
    }

    init {
        KumoCoreNative.ensureLoaded()
    }

    private inline fun <reified T> decodeEnvelope(raw: String): Result<T> {
        return runCatching {
            val env = json.decodeFromString<BridgeEnvelope<T>>(raw)
            if (env.ok && env.data != null) {
                env.data
            } else {
                error(env.error ?: "Unknown Rust bridge error")
            }
        }
    }

    suspend fun checkHealth(backendUrl: String): Boolean = withContext(Dispatchers.IO) {
        decodeEnvelope<HealthResult>(KumoCoreNative.nativeCheckHealth(backendUrl))
            .getOrNull()?.healthy ?: false
    }

    suspend fun loadWorkspace(backendUrl: String): Result<WorkspaceSnapshot> =
        withContext(Dispatchers.IO) {
            decodeEnvelope(KumoCoreNative.nativeLoadWorkspace(backendUrl))
        }

    suspend fun projectSchedule(
        events: List<KumoEvent>,
        tasks: List<KumoTask>,
        view: ScheduleView,
        offset: Int,
    ): Result<CalendarSpec> = withContext(Dispatchers.IO) {
        @Serializable
        data class Req(
            val events: List<KumoEvent>,
            val tasks: List<KumoTask>,
            val view: ScheduleView,
            val offset: Int,
        )
        val payload = json.encodeToString(Req(events, tasks, view, offset))
        decodeEnvelope(KumoCoreNative.nativeProjectSchedule(payload))
    }

    suspend fun acceptProposal(
        backendUrl: String,
        userId: Long,
        proposal: ProposalDto,
    ): Result<JsonObject> = withContext(Dispatchers.IO) {
        @Serializable
        data class Req(
            val backend_url: String,
            val user_id: Long,
            val proposal: ProposalDto,
        )
        val payload = json.encodeToString(Req(backendUrl, userId, proposal))
        decodeEnvelope(KumoCoreNative.nativeAcceptProposal(payload))
    }

    suspend fun updateWeights(
        backendUrl: String,
        userId: Long,
        weights: UserWeights,
    ): Result<UserWeights> = withContext(Dispatchers.IO) {
        @Serializable
        data class Req(
            val backend_url: String,
            val user_id: Long,
            val weights: UserWeights,
        )
        val payload = json.encodeToString(Req(backendUrl, userId, weights))
        decodeEnvelope(KumoCoreNative.nativeUpdateWeights(payload))
    }

    suspend fun resetWeights(backendUrl: String, userId: Long): Result<UserWeights> =
        withContext(Dispatchers.IO) {
            val payload = buildJsonObject {
                put("backend_url", backendUrl)
                put("user_id", userId)
            }.toString()
            decodeEnvelope(KumoCoreNative.nativeResetWeights(payload))
        }

    suspend fun saveProfileSettings(
        backendUrl: String,
        userId: Long,
        profile: UserProfile,
    ): Result<UserProfile> = withContext(Dispatchers.IO) {
        @Serializable
        data class Req(
            val backend_url: String,
            val user_id: Long,
            val profile: UserProfile,
        )
        val payload = json.encodeToString(Req(backendUrl, userId, profile))
        decodeEnvelope(KumoCoreNative.nativeSaveProfileSettings(payload))
    }

    suspend fun extractPdfBytes(fileName: String, bytes: ByteArray): Result<ExtractedPdfPayload> =
        withContext(Dispatchers.IO) {
            decodeEnvelope(KumoCoreNative.nativeExtractPdfBytes(fileName, bytes))
        }

    suspend fun buildSystemPrompt(
        profile: UserProfile,
        tasks: List<KumoTask>,
        events: List<KumoEvent>,
        attachedPdfs: List<String>,
        includeTextToolInstructions: Boolean,
    ): Result<SystemPromptPayload> = withContext(Dispatchers.IO) {
        @Serializable
        data class Req(
            val profile: UserProfile,
            val existing_tasks: List<KumoTask>,
            val existing_events: List<KumoEvent>,
            val attached_pdfs: List<String>,
            val include_text_tool_instructions: Boolean,
        )
        val payload = json.encodeToString(
            Req(profile, tasks, events, attachedPdfs, includeTextToolInstructions)
        )
        decodeEnvelope(KumoCoreNative.nativeBuildSystemPrompt(payload))
    }

    suspend fun executeTool(
        backendUrl: String,
        userId: Long,
        toolName: String,
        argumentsJson: String,
        gmail: GmailConfig,
    ): Result<ToolExecPayload> = withContext(Dispatchers.IO) {
        @Serializable
        data class Req(
            val backend_url: String,
            val user_id: Long,
            val tool_name: String,
            val arguments_json: String,
            val gmail: GmailConfig,
        )
        val payload = json.encodeToString(Req(backendUrl, userId, toolName, argumentsJson, gmail))
        decodeEnvelope(KumoCoreNative.nativeExecuteTool(payload))
    }

    suspend fun parseInlineTools(rawText: String): Result<ParsedInlineToolsPayload> =
        withContext(Dispatchers.IO) {
            decodeEnvelope(KumoCoreNative.nativeParseInlineTools(rawText))
        }

    suspend fun runRustChatTurn(
        settings: MobileSettings,
        userId: Long,
        history: List<ChatTurnDto>,
        tasks: List<KumoTask>,
        events: List<KumoEvent>,
        attachedPdfs: List<String>,
        onDelta: (String) -> Unit,
    ): Result<AgentTurnResponse> = withContext(Dispatchers.IO) {
        @Serializable
        data class Req(
            val mode: LlmBackendMode,
            val backend_url: String,
            val user_id: Long,
            val remote_base_url: String,
            val remote_model: String,
            val remote_api_key: String?,
            val profile: UserProfile,
            val history: List<ChatTurnDto>,
            val existing_tasks: List<KumoTask>,
            val existing_events: List<KumoEvent>,
            val attached_pdfs: List<String>,
            val gmail: GmailConfig,
        )
        val payload = json.encodeToString(
            Req(
                mode = settings.llmMode,
                backend_url = settings.backendUrl,
                user_id = userId,
                remote_base_url = settings.remoteBaseUrl,
                remote_model = settings.remoteModel,
                remote_api_key = settings.remoteApiKey.ifBlank { null },
                profile = settings.profile,
                history = history,
                existing_tasks = tasks,
                existing_events = events,
                attached_pdfs = attachedPdfs,
                gmail = settings.gmail,
            )
        )
        val raw = KumoCoreNative.nativeRunChatTurn(
            payload,
            KumoCoreNative.TokenStreamCallback { delta -> onDelta(delta) }
        )
        decodeEnvelope(raw)
    }

    suspend fun ggufStatus(): Result<GgufStatus> = withContext(Dispatchers.IO) {
        decodeEnvelope(KumoCoreNative.nativeGgufStatus())
    }

    suspend fun ggufLoad(
        modelPath: String,
        contextSize: Int,
        gpuLayers: Int,
        threads: Int,
    ): Result<GgufStatus> = withContext(Dispatchers.IO) {
        val payload = buildJsonObject {
            put("model_path", modelPath)
            put("context_size", contextSize)
            put("gpu_layers", gpuLayers)
            put("threads", threads)
        }.toString()
        decodeEnvelope(KumoCoreNative.nativeGgufLoad(payload))
    }

    suspend fun ggufUnload(): Result<GgufStatus> = withContext(Dispatchers.IO) {
        decodeEnvelope(KumoCoreNative.nativeGgufUnload())
    }
}
