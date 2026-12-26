package dev.kumo.mobile.ui

import android.app.Application
import android.net.Uri
import android.provider.OpenableColumns
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.kumo.mobile.core.AppPage
import dev.kumo.mobile.core.AttachedPdf
import dev.kumo.mobile.core.CalendarSpec
import dev.kumo.mobile.core.ChatTurnDto
import dev.kumo.mobile.core.ChatUiMessage
import dev.kumo.mobile.core.GgufStatus
import dev.kumo.mobile.core.KumoCoreNative
import dev.kumo.mobile.core.KumoEvent
import dev.kumo.mobile.core.KumoRepository
import dev.kumo.mobile.core.KumoTask
import dev.kumo.mobile.core.LlmBackendMode
import dev.kumo.mobile.core.MobileSettings
import dev.kumo.mobile.core.ProposalDto
import dev.kumo.mobile.core.ScheduleView
import dev.kumo.mobile.core.SettingsStore
import dev.kumo.mobile.core.UserWeights
import dev.kumo.mobile.llm.LiteRtLmEngine
import dev.kumo.mobile.llm.MobileLlmOrchestrator
import dev.kumo.mobile.llm.ModelCatalogEntry
import dev.kumo.mobile.llm.ModelDownloader
import dev.kumo.mobile.llm.ModelFormat
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.util.concurrent.atomic.AtomicLong

data class KumoUiState(
    val activePage: AppPage = AppPage.CHAT,
    val settings: MobileSettings = MobileSettings(),
    val isConnected: Boolean = false,
    val userId: Long = 1L,
    val tasks: List<KumoTask> = emptyList(),
    val events: List<KumoEvent> = emptyList(),
    val weights: UserWeights = UserWeights(),
    val scheduleView: ScheduleView = ScheduleView.DAILY,
    val periodOffset: Int = 0,
    val calendarSpec: CalendarSpec = CalendarSpec(),
    val messages: List<ChatUiMessage> = emptyList(),
    val proposals: List<ProposalDto> = emptyList(),
    val busyProposalIds: Set<Long> = emptySet(),
    val attachedPdfs: List<AttachedPdf> = emptyList(),
    val isSending: Boolean = false,
    val ggufStatus: GgufStatus = GgufStatus(),
    val liteRtStatusLabel: String = "Not loaded",
    val localModels: List<File> = emptyList(),
    val downloadingModelId: String? = null,
    val downloadProgress: Float = 0f,
    val hfToken: String = "",
    val feedbackMessage: String? = null,
) {
    fun activeEngineLabel(): String = when (settings.llmMode) {
        LlmBackendMode.LITE_RT_LM -> if (liteRtStatusLabel.startsWith("LiteRT")) liteRtStatusLabel else {
            if (settings.liteRtUseGpu) "LiteRT-LM · GPU" else "LiteRT-LM · CPU"
        }
        LlmBackendMode.EMBEDDED_GGUF -> when {
            ggufStatus.loaded && ggufStatus.compiledWithVulkan -> "Rust GGUF · Vulkan"
            ggufStatus.loaded -> "Rust GGUF · CPU"
            ggufStatus.compiledWithVulkan -> "Rust GGUF (Vulkan ready)"
            else -> "Rust GGUF (unloaded)"
        }
        LlmBackendMode.REMOTE_OPEN_AI -> "Remote · ${settings.remoteModel.ifBlank { "Basalt" }}"
    }
}

class KumoViewModel(application: Application) : AndroidViewModel(application) {
    private val settingsStore = SettingsStore(application)
    private val repo = KumoRepository()
    private val liteRtEngine = LiteRtLmEngine()
    private val orchestrator = MobileLlmOrchestrator(repo, liteRtEngine)
    private val downloader = ModelDownloader(application)
    private val nextId = AtomicLong(1L)

    private val _uiState = MutableStateFlow(KumoUiState())
    val uiState: StateFlow<KumoUiState> = _uiState.asStateFlow()

    private var downloadJob: Job? = null
    private var pollJob: Job? = null

    init {
        val loaded = settingsStore.load()
        _uiState.update {
            it.copy(
                settings = loaded,
                localModels = downloader.listLocalModels(),
            )
        }
        refreshGgufStatus()
        syncWorkspace()
        startLiveEventsWs(loaded.backendUrl)
        startBackgroundRefresh()
    }

    private fun startLiveEventsWs(backendUrl: String) {
        if (backendUrl.isBlank()) return
        KumoCoreNative.ensureLoaded()
        KumoCoreNative.nativeStartEventsWs(
            backendUrl,
            KumoCoreNative.EventsWsCallback {
                syncWorkspace(silent = true)
            },
        )
    }

    private fun startBackgroundRefresh() {
        pollJob?.cancel()
        pollJob = viewModelScope.launch {
            while (isActive) {
                delay(30_000L)
                if (_uiState.value.isConnected) {
                    syncWorkspace(silent = true)
                }
            }
        }
    }

    fun selectPage(page: AppPage) {
        _uiState.update { it.copy(activePage = page) }
        if (page == AppPage.SCHEDULE) {
            reprojectSchedule()
        } else if (page == AppPage.SETTINGS) {
            syncWorkspace(silent = true)
        }
    }

    fun updateSettings(updated: MobileSettings) {
        val backendChanged = updated.backendUrl != _uiState.value.settings.backendUrl
        settingsStore.save(updated)
        _uiState.update { it.copy(settings = updated) }
        if (backendChanged) {
            startLiveEventsWs(updated.backendUrl)
        }
    }

    fun updateHfToken(token: String) {
        _uiState.update { it.copy(hfToken = token) }
    }

    fun clearFeedback() {
        _uiState.update { it.copy(feedbackMessage = null) }
    }

    fun syncWorkspace(silent: Boolean = false) {
        viewModelScope.launch {
            val url = _uiState.value.settings.backendUrl
            val res = repo.loadWorkspace(url)
            res.onSuccess { snap ->
                val mergedSettings = _uiState.value.settings.copy(profile = snap.profile)
                settingsStore.save(mergedSettings)
                _uiState.update {
                    it.copy(
                        isConnected = snap.healthy,
                        userId = snap.user.id,
                        settings = mergedSettings,
                        tasks = snap.tasks,
                        events = snap.events,
                        weights = snap.weights,
                        feedbackMessage = if (silent) it.feedbackMessage else "Synced prompts, weights & schedule (${snap.tasks.size} tasks, ${snap.events.size} events)",
                    )
                }
                reprojectSchedule()
            }.onFailure { err ->
                _uiState.update {
                    it.copy(
                        isConnected = false,
                        feedbackMessage = if (silent) it.feedbackMessage else "Backend offline: ${err.message}",
                    )
                }
                reprojectSchedule()
            }
        }
    }

    fun selectScheduleView(view: ScheduleView) {
        _uiState.update { it.copy(scheduleView = view, periodOffset = 0) }
        reprojectSchedule()
    }

    fun stepPeriod(delta: Int) {
        _uiState.update { it.copy(periodOffset = it.periodOffset + delta) }
        reprojectSchedule()
    }

    fun resetPeriodToday() {
        _uiState.update { it.copy(periodOffset = 0) }
        reprojectSchedule()
    }

    private fun reprojectSchedule() {
        viewModelScope.launch {
            val s = _uiState.value
            repo.projectSchedule(s.events, s.tasks, s.scheduleView, s.periodOffset)
                .onSuccess { spec ->
                    _uiState.update { it.copy(calendarSpec = spec) }
                }
        }
    }

    fun sendMessage(rawText: String) {
        val text = rawText.trim()
        if (text.isEmpty() || _uiState.value.isSending) return

        val userMsg = ChatUiMessage(
            id = nextId.getAndIncrement(),
            isUser = true,
            text = text,
        )
        val assistantId = nextId.getAndIncrement()
        val placeholder = ChatUiMessage(
            id = assistantId,
            isUser = false,
            text = "",
            meta = _uiState.value.activeEngineLabel(),
            isStreaming = true,
        )

        val historySnapshot = (_uiState.value.messages + userMsg).map {
            ChatTurnDto(role = if (it.isUser) "user" else "assistant", content = it.text)
        }
        val stateSnap = _uiState.value

        _uiState.update {
            it.copy(
                messages = it.messages + userMsg + placeholder,
                isSending = true,
            )
        }

        viewModelScope.launch {
            val pdfContexts = stateSnap.attachedPdfs.map { it.llmContext }
            val result = orchestrator.runChatTurn(
                settings = stateSnap.settings,
                userId = stateSnap.userId,
                history = historySnapshot,
                tasks = stateSnap.tasks,
                events = stateSnap.events,
                attachedPdfs = pdfContexts,
                onDelta = { delta ->
                    _uiState.update { cur ->
                        cur.copy(
                            messages = cur.messages.map { m ->
                                if (m.id == assistantId) m.copy(text = m.text + delta) else m
                            }
                        )
                    }
                },
            )

            result.onSuccess { resp ->
                val assignedProposals = resp.proposals.map { p ->
                    if (p.proposalId == 0L) p.copy(proposalId = nextId.getAndIncrement()) else p
                }
                val toolMeta = if (resp.toolTrace.isEmpty()) {
                    stateSnap.activeEngineLabel()
                } else {
                    "${stateSnap.activeEngineLabel()} · tools: ${resp.toolTrace.joinToString(", ")}"
                }
                _uiState.update { cur ->
                    cur.copy(
                        isSending = false,
                        liteRtStatusLabel = liteRtEngine.statusLabel(),
                        proposals = cur.proposals + assignedProposals,
                        messages = cur.messages.map { m ->
                            if (m.id == assistantId) {
                                m.copy(
                                    text = resp.reply.ifBlank { m.text.ifBlank { "Done." } },
                                    meta = toolMeta,
                                    isStreaming = false,
                                )
                            } else m
                        },
                    )
                }
            }.onFailure { err ->
                _uiState.update { cur ->
                    cur.copy(
                        isSending = false,
                        messages = cur.messages.map { m ->
                            if (m.id == assistantId) {
                                m.copy(
                                    text = "Error: ${err.message ?: "LLM call failed"}",
                                    meta = "Check Settings → LLM Engine",
                                    isStreaming = false,
                                )
                            } else m
                        },
                    )
                }
            }
        }
    }

    fun clearChat() {
        _uiState.update {
            it.copy(
                messages = emptyList(),
                attachedPdfs = emptyList(),
                feedbackMessage = "Chat cleared",
            )
        }
    }

    fun acceptProposal(proposal: ProposalDto) {
        val pid = proposal.proposalId
        _uiState.update { it.copy(busyProposalIds = it.busyProposalIds + pid) }
        viewModelScope.launch {
            val s = _uiState.value
            repo.acceptProposal(s.settings.backendUrl, s.userId, proposal)
                .onSuccess {
                    _uiState.update { cur ->
                        cur.copy(
                            proposals = cur.proposals.filterNot { it.proposalId == pid },
                            busyProposalIds = cur.busyProposalIds - pid,
                            feedbackMessage = "Saved to Kumo backend",
                        )
                    }
                    syncWorkspace(silent = true)
                }
                .onFailure { err ->
                    _uiState.update { cur ->
                        cur.copy(
                            busyProposalIds = cur.busyProposalIds - pid,
                            feedbackMessage = "Failed saving proposal: ${err.message}",
                        )
                    }
                }
        }
    }

    fun cancelProposal(proposal: ProposalDto) {
        _uiState.update { cur ->
            cur.copy(proposals = cur.proposals.filterNot { it.proposalId == proposal.proposalId })
        }
    }

    fun attachPdfFromUri(uri: Uri) {
        viewModelScope.launch {
            val app = getApplication<Application>()
            val result = withContext(Dispatchers.IO) {
                runCatching {
                    val name = resolveDisplayName(app, uri) ?: "document.pdf"
                    val bytes = app.contentResolver.openInputStream(uri)?.use { it.readBytes() }
                        ?: error("Could not read selected PDF")
                    name to bytes
                }
            }
            result.onSuccess { (name, bytes) ->
                repo.extractPdfBytes(name, bytes)
                    .onSuccess { extracted ->
                        _uiState.update { cur ->
                            cur.copy(
                                attachedPdfs = cur.attachedPdfs + AttachedPdf(
                                    id = nextId.getAndIncrement(),
                                    fileName = extracted.fileName,
                                    llmContext = extracted.llmContext,
                                    truncated = extracted.truncated,
                                ),
                                feedbackMessage = "Attached ${extracted.fileName}",
                            )
                        }
                    }
                    .onFailure { err ->
                        _uiState.update { it.copy(feedbackMessage = "PDF extract failed: ${err.message}") }
                    }
            }.onFailure { err ->
                _uiState.update { it.copy(feedbackMessage = "PDF open failed: ${err.message}") }
            }
        }
    }

    fun removePdf(id: Long) {
        _uiState.update { cur ->
            cur.copy(attachedPdfs = cur.attachedPdfs.filterNot { it.id == id })
        }
    }

    fun importModelFromUri(uri: Uri, format: ModelFormat) {
        viewModelScope.launch {
            val fallback = if (format == ModelFormat.LITERT_LM) "gemma4.litertlm" else "gemma4.gguf"
            _uiState.update { it.copy(feedbackMessage = "Importing model into app storage…") }
            downloader.importFromUri(uri, fallback)
                .onSuccess { file ->
                    selectLocalModel(file)
                    _uiState.update {
                        it.copy(
                            localModels = downloader.listLocalModels(),
                            feedbackMessage = "Imported ${file.name}",
                        )
                    }
                }
                .onFailure { err ->
                    _uiState.update { it.copy(feedbackMessage = "Model import failed: ${err.message}") }
                }
        }
    }

    fun downloadModel(entry: ModelCatalogEntry) {
        if (_uiState.value.downloadingModelId != null) return
        downloadJob = viewModelScope.launch {
            _uiState.update {
                it.copy(
                    downloadingModelId = entry.id,
                    downloadProgress = 0f,
                    feedbackMessage = "Downloading ${entry.displayName}…",
                )
            }
            val token = _uiState.value.hfToken.trim().ifEmpty { null }
            downloader.download(entry, bearerToken = token) { downloaded, total ->
                val progress = if (total > 0L) (downloaded.toFloat() / total.toFloat()).coerceIn(0f, 1f) else 0f
                _uiState.update { it.copy(downloadProgress = progress) }
            }.onSuccess { file ->
                selectLocalModel(file)
                _uiState.update {
                    it.copy(
                        downloadingModelId = null,
                        downloadProgress = 1f,
                        localModels = downloader.listLocalModels(),
                        feedbackMessage = "Downloaded ${file.name}",
                    )
                }
            }.onFailure { err ->
                _uiState.update {
                    it.copy(
                        downloadingModelId = null,
                        downloadProgress = 0f,
                        feedbackMessage = "Download failed: ${err.message}",
                    )
                }
            }
        }
    }

    fun selectLocalModel(file: File) {
        val cur = _uiState.value.settings
        val updated = if (file.name.endsWith(".litertlm", ignoreCase = true)) {
            cur.copy(llmMode = LlmBackendMode.LITE_RT_LM, liteRtModelPath = file.absolutePath)
        } else {
            cur.copy(llmMode = LlmBackendMode.EMBEDDED_GGUF, ggufModelPath = file.absolutePath)
        }
        updateSettings(updated)
    }

    fun deleteLocalModel(file: File) {
        downloader.deleteModel(file.absolutePath)
        _uiState.update {
            it.copy(
                localModels = downloader.listLocalModels(),
                feedbackMessage = "Removed ${file.name}",
            )
        }
    }

    fun loadActiveModel() {
        viewModelScope.launch {
            val s = _uiState.value.settings
            when (s.llmMode) {
                LlmBackendMode.LITE_RT_LM -> {
                    _uiState.update { it.copy(feedbackMessage = "Loading Gemma 4 into LiteRT-LM…") }
                    liteRtEngine.ensureLoaded(
                        modelPath = s.liteRtModelPath,
                        useGpu = s.liteRtUseGpu,
                        maxNumTokens = s.profile.maxTokens.coerceIn(1024, 8192),
                    ).onSuccess { label ->
                        _uiState.update {
                            it.copy(
                                liteRtStatusLabel = label,
                                feedbackMessage = "Loaded ($label)",
                            )
                        }
                    }.onFailure { err ->
                        _uiState.update {
                            it.copy(
                                liteRtStatusLabel = liteRtEngine.statusLabel(),
                                feedbackMessage = "LiteRT-LM load failed: ${err.message}",
                            )
                        }
                    }
                }
                LlmBackendMode.EMBEDDED_GGUF -> {
                    _uiState.update { it.copy(feedbackMessage = "Loading GGUF into Rust llama-cpp-2…") }
                    repo.ggufLoad(
                        modelPath = s.ggufModelPath,
                        contextSize = s.ggufContextSize,
                        gpuLayers = s.ggufGpuLayers,
                        threads = s.ggufThreads,
                    ).onSuccess { status ->
                        _uiState.update {
                            it.copy(
                                ggufStatus = status,
                                feedbackMessage = "Loaded GGUF model",
                            )
                        }
                    }.onFailure { err ->
                        _uiState.update { it.copy(feedbackMessage = "GGUF load failed: ${err.message}") }
                    }
                }
                LlmBackendMode.REMOTE_OPEN_AI -> {
                    _uiState.update { it.copy(feedbackMessage = "Remote mode connects on demand") }
                }
            }
        }
    }

    fun unloadActiveModel() {
        viewModelScope.launch {
            liteRtEngine.unload()
            repo.ggufUnload().onSuccess { st ->
                _uiState.update {
                    it.copy(
                        ggufStatus = st,
                        liteRtStatusLabel = liteRtEngine.statusLabel(),
                        feedbackMessage = "Unloaded on-device model to free RAM",
                    )
                }
            }
        }
    }

    private fun refreshGgufStatus() {
        viewModelScope.launch {
            repo.ggufStatus().onSuccess { st ->
                _uiState.update { it.copy(ggufStatus = st) }
            }
        }
    }

    fun saveProfileToBackend() {
        viewModelScope.launch {
            val s = _uiState.value
            repo.saveProfileSettings(s.settings.backendUrl, s.userId, s.settings.profile)
                .onSuccess { saved ->
                    val updatedSettings = _uiState.value.settings.copy(profile = saved)
                    settingsStore.save(updatedSettings)
                    _uiState.update {
                        it.copy(
                            settings = updatedSettings,
                            feedbackMessage = "Prompts & settings synced across devices",
                        )
                    }
                }
                .onFailure { err ->
                    _uiState.update {
                        it.copy(feedbackMessage = "Saved locally (backend offline: ${err.message})")
                    }
                }
        }
    }

    fun saveWeights(weights: UserWeights) {
        viewModelScope.launch {
            val s = _uiState.value
            repo.updateWeights(s.settings.backendUrl, s.userId, weights)
                .onSuccess { saved ->
                    _uiState.update {
                        it.copy(
                            weights = saved,
                            feedbackMessage = "Weights saved & recalculated on backend",
                        )
                    }
                }
                .onFailure { err ->
                    _uiState.update { it.copy(feedbackMessage = "Failed saving weights: ${err.message}") }
                }
        }
    }

    fun resetWeights() {
        viewModelScope.launch {
            val s = _uiState.value
            repo.resetWeights(s.settings.backendUrl, s.userId)
                .onSuccess { reset ->
                    _uiState.update {
                        it.copy(
                            weights = reset,
                            feedbackMessage = "Backend weights reset to defaults",
                        )
                    }
                }
                .onFailure { err ->
                    _uiState.update { it.copy(feedbackMessage = "Reset failed: ${err.message}") }
                }
        }
    }

    private fun resolveDisplayName(app: Application, uri: Uri): String? {
        app.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { cursor ->
                val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                if (idx >= 0 && cursor.moveToFirst()) {
                    return cursor.getString(idx)
                }
            }
        return uri.lastPathSegment?.substringAfterLast('/')
    }

    override fun onCleared() {
        super.onCleared()
        downloadJob?.cancel()
        pollJob?.cancel()
        runCatching { KumoCoreNative.nativeStopEventsWs() }
    }
}
