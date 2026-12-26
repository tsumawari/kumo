package dev.kumo.mobile.core

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement

@Serializable
data class BridgeEnvelope<T>(
    val ok: Boolean,
    val data: T? = null,
    val error: String? = null,
)

@Serializable
data class HealthResult(val healthy: Boolean)

@Serializable
data class KumoUser(
    val id: Long = 0,
    val name: String = "",
    val email: String = "",
)

@Serializable
data class KumoTask(
    val id: Long = 0,
    @SerialName("user_id") val userId: Long = 0,
    val title: String = "",
    val description: String = "",
    val category: String = "General",
    val deadline: String = "",
    val enjoyment: Int = 5,
    val priority: Int = 5,
    @SerialName("work_time_hours") val workTimeHours: Double = 1.0,
    val finished: Boolean = false,
)

@Serializable
data class KumoEvent(
    val id: Long = 0,
    @SerialName("user_id") val userId: Long = 0,
    val title: String = "",
    val category: String = "General",
    val start: String = "",
    val end: String = "",
    val priority: Int = 2,
)

@Serializable
data class UserWeights(
    @SerialName("importance_weight") val importanceWeight: Double = 1.0,
    @SerialName("time_of_work_weight") val timeOfWorkWeight: Double = 1.0,
    @SerialName("deadline_weight") val deadlineWeight: Double = 0.25,
    @SerialName("thresh_work") val threshWork: Double = 0.0,
    @SerialName("importance_exponent") val importanceExponent: Double = 1.5,
    @SerialName("pressure_component") val pressureComponent: Double = 1.2,
    @SerialName("deadline_buffer") val deadlineBuffer: Double = 1.0,
    @SerialName("enjoyment_weight") val enjoymentWeight: Double = 1.2,
    @SerialName("slack_deadline_weight") val slackDeadlineWeight: Double = 3.0,
    @SerialName("deadline_cap") val deadlineCap: Double = 168.0,
)

@Serializable
data class WorkspaceSnapshot(
    val healthy: Boolean = false,
    val user: KumoUser = KumoUser(),
    val tasks: List<KumoTask> = emptyList(),
    val events: List<KumoEvent> = emptyList(),
    val weights: UserWeights = UserWeights(),
    val profile: UserProfile = UserProfile(),
)

@Serializable
enum class ScheduleView {
    @SerialName("daily") DAILY,
    @SerialName("weekly") WEEKLY,
    @SerialName("monthly") MONTHLY,
}

@Serializable
enum class EventTone {
    @SerialName("sky") SKY,
    @SerialName("deep") DEEP,
    @SerialName("mint") MINT,
}

@Serializable
data class CalendarBlock(
    @SerialName("event_id") val eventId: Long = 0,
    val title: String = "",
    val subtitle: String = "",
    val start: Double = 0.0,
    val end: Double = 1.0,
    val tone: EventTone = EventTone.SKY,
)

@Serializable
data class DeadlineMarker(
    @SerialName("task_id") val taskId: Long = 0,
    val title: String = "",
    @SerialName("unit_pos") val unitPos: Double = 0.0,
    val priority: Int = 5,
)

@Serializable
data class CalendarColumn(
    val title: String = "",
    val subtitle: String = "",
    @SerialName("is_current") val isCurrent: Boolean = false,
    @SerialName("now_marker") val nowMarker: Double? = null,
    val blocks: List<CalendarBlock> = emptyList(),
    val deadlines: List<DeadlineMarker> = emptyList(),
)

@Serializable
data class CalendarSpec(
    val view: ScheduleView = ScheduleView.DAILY,
    @SerialName("period_label") val periodLabel: String = "",
    @SerialName("units_per_column") val unitsPerColumn: Int = 24,
    @SerialName("unit_labels") val unitLabels: List<String> = emptyList(),
    @SerialName("row_height") val rowHeight: Double = 44.0,
    @SerialName("initial_scroll_unit") val initialScrollUnit: Double = 7.0,
    val columns: List<CalendarColumn> = emptyList(),
)

@Serializable
data class ProposalDto(
    val kind: String, // "task" | "event" | "delete_event"
    @SerialName("proposal_id") val proposalId: Long = 0,
    val task: KumoTask? = null,
    val event: KumoEvent? = null,
)

@Serializable
data class UserProfile(
    val description: String = "",
    @SerialName("system_prompt_extra") val systemPromptExtra: String = "",
    @SerialName("context_past_days") val contextPastDays: Int = 3,
    @SerialName("context_future_days") val contextFutureDays: Int = 14,
    @SerialName("auto_sync_on_open") val autoSyncOnOpen: Boolean = true,
    @SerialName("last_auto_sync_date") val lastAutoSyncDate: String = "",
    val temperature: Float = 0.4f,
    @SerialName("max_tokens") val maxTokens: Int = 1024,
)

@Serializable
enum class LlmBackendMode {
    @SerialName("lite_rt_lm") LITE_RT_LM,
    @SerialName("embedded_gguf") EMBEDDED_GGUF,
    @SerialName("remote_open_ai") REMOTE_OPEN_AI,
}

@Serializable
data class GmailConfig(
    @SerialName("access_token") val accessToken: String = "",
    @SerialName("refresh_token") val refreshToken: String = "",
    @SerialName("client_id") val clientId: String = "",
    @SerialName("client_secret") val clientSecret: String = "",
)

@Serializable
data class MobileSettings(
    val backendUrl: String = "http://10.0.2.2:47821",
    val llmMode: LlmBackendMode = LlmBackendMode.LITE_RT_LM,
    val liteRtModelPath: String = "",
    val liteRtUseGpu: Boolean = true,
    val ggufModelPath: String = "",
    val ggufContextSize: Int = 4096,
    val ggufGpuLayers: Int = 99,
    val ggufThreads: Int = 4,
    val remoteBaseUrl: String = "http://10.0.2.2:28477/v1",
    val remoteModel: String = "gemma4-26b",
    val remoteApiKey: String = "",
    val profile: UserProfile = UserProfile(),
    val gmail: GmailConfig = GmailConfig(),
)

@Serializable
data class ChatTurnDto(
    val role: String,
    val content: String? = null,
)

@Serializable
data class AgentTurnResponse(
    val reply: String = "",
    val proposals: List<ProposalDto> = emptyList(),
    @SerialName("tool_trace") val toolTrace: List<String> = emptyList(),
)

@Serializable
data class SystemPromptPayload(
    @SerialName("system_prompt") val systemPrompt: String = "",
    @SerialName("tool_schemas") val toolSchemas: List<JsonElement> = emptyList(),
)

@Serializable
data class ToolExecPayload(
    @SerialName("output_json") val outputJson: String = "",
    val proposal: ProposalDto? = null,
)

@Serializable
data class ParsedToolCallDto(
    val id: String = "",
    val function: ParsedToolFnDto = ParsedToolFnDto(),
)

@Serializable
data class ParsedToolFnDto(
    val name: String = "",
    val arguments: String = "{}",
)

@Serializable
data class ParsedInlineToolsPayload(
    @SerialName("visible_text") val visibleText: String = "",
    @SerialName("tool_calls") val toolCalls: List<ParsedToolCallDto> = emptyList(),
)

@Serializable
data class ExtractedPdfPayload(
    @SerialName("file_name") val fileName: String = "",
    val text: String = "",
    val truncated: Boolean = false,
    @SerialName("llm_context") val llmContext: String = "",
)

@Serializable
data class GgufStatus(
    @SerialName("compiled_with_gguf") val compiledWithGguf: Boolean = false,
    @SerialName("compiled_with_vulkan") val compiledWithVulkan: Boolean = false,
    val loaded: Boolean = false,
    @SerialName("model_path") val modelPath: String = "",
)

data class ChatUiMessage(
    val id: Long,
    val isUser: Boolean,
    val text: String,
    val meta: String = "",
    val isStreaming: Boolean = false,
)

data class AttachedPdf(
    val id: Long,
    val fileName: String,
    val llmContext: String,
    val truncated: Boolean,
)

enum class AppPage {
    CHAT,
    SCHEDULE,
    SETTINGS,
}
