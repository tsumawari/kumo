package dev.kumo.mobile

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.kumo.mobile.core.AppPage
import dev.kumo.mobile.llm.ModelFormat
import dev.kumo.mobile.ui.KumoViewModel
import dev.kumo.mobile.ui.components.KumoTopBar
import dev.kumo.mobile.ui.screens.ChatScreen
import dev.kumo.mobile.ui.screens.ScheduleScreen
import dev.kumo.mobile.ui.screens.SettingsScreen
import dev.kumo.mobile.ui.theme.KumoBackgroundBrush
import dev.kumo.mobile.ui.theme.KumoGlassBorder
import dev.kumo.mobile.ui.theme.KumoGlassCard
import dev.kumo.mobile.ui.theme.KumoTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            KumoTheme {
                KumoMobileApp()
            }
        }
    }
}

@Composable
private fun KumoMobileApp(vm: KumoViewModel = viewModel()) {
    val state by vm.uiState.collectAsState()
    val snackbarHostState = remember { SnackbarHostState() }
    var pendingModelFormat by remember { mutableStateOf(ModelFormat.LITERT_LM) }
    val lifecycleOwner = LocalLifecycleOwner.current

    // Fetch latest prompts, weights, tasks & events every time the app is opened/resumed
    DisposableEffect(lifecycleOwner) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) {
                vm.syncWorkspace(silent = true)
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    val pdfPickerLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument()
    ) { uri ->
        if (uri != null) {
            vm.attachPdfFromUri(uri)
        }
    }

    val modelPickerLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument()
    ) { uri ->
        if (uri != null) {
            vm.importModelFromUri(uri, pendingModelFormat)
        }
    }

    LaunchedEffect(state.feedbackMessage) {
        val msg = state.feedbackMessage
        if (!msg.isNullOrBlank()) {
            snackbarHostState.showSnackbar(msg)
            vm.clearFeedback()
        }
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(KumoBackgroundBrush)
            .safeDrawingPadding()
            .imePadding()
            .padding(horizontal = 10.dp, vertical = 8.dp),
    ) {
        // Main frosted-glass card matching desktop `.kumo-card`
        Column(
            modifier = Modifier
                .fillMaxSize()
                .clip(RoundedCornerShape(26.dp))
                .background(KumoGlassCard)
                .border(1.5.dp, KumoGlassBorder, RoundedCornerShape(26.dp))
                .padding(horizontal = 14.dp, vertical = 12.dp),
        ) {
            KumoTopBar(
                activePage = state.activePage,
                isConnected = state.isConnected,
                onSelectPage = vm::selectPage,
                modifier = Modifier.fillMaxWidth(),
            )

            Spacer(modifier = Modifier.height(10.dp))

            when (state.activePage) {
                AppPage.CHAT -> ChatScreen(
                    messages = state.messages,
                    proposals = state.proposals,
                    busyProposalIds = state.busyProposalIds,
                    attachedPdfs = state.attachedPdfs,
                    isSending = state.isSending,
                    activeEngineLabel = state.activeEngineLabel(),
                    onSendMessage = vm::sendMessage,
                    onAcceptProposal = vm::acceptProposal,
                    onCancelProposal = vm::cancelProposal,
                    onPickPdf = { pdfPickerLauncher.launch(arrayOf("application/pdf")) },
                    onRemovePdf = vm::removePdf,
                    modifier = Modifier.weight(1f),
                )

                AppPage.SCHEDULE -> ScheduleScreen(
                    spec = state.calendarSpec,
                    selectedView = state.scheduleView,
                    onSelectView = vm::selectScheduleView,
                    onPrevPeriod = { vm.stepPeriod(-1) },
                    onNextPeriod = { vm.stepPeriod(1) },
                    onToday = vm::resetPeriodToday,
                    onRefresh = { vm.syncWorkspace() },
                    modifier = Modifier.weight(1f),
                )

                AppPage.SETTINGS -> SettingsScreen(
                    settings = state.settings,
                    weights = state.weights,
                    isConnected = state.isConnected,
                    ggufStatus = state.ggufStatus,
                    liteRtStatusLabel = state.liteRtStatusLabel,
                    localModels = state.localModels,
                    downloadingModelId = state.downloadingModelId,
                    downloadProgress = state.downloadProgress,
                    hfToken = state.hfToken,
                    feedbackMessage = state.feedbackMessage,
                    onHfTokenChange = vm::updateHfToken,
                    onUpdateSettings = vm::updateSettings,
                    onTestAndSyncBackend = { vm.syncWorkspace() },
                    onPickModelFile = { fmt ->
                        pendingModelFormat = fmt
                        modelPickerLauncher.launch(arrayOf("*/*"))
                    },
                    onDownloadModel = vm::downloadModel,
                    onSelectLocalModel = vm::selectLocalModel,
                    onDeleteLocalModel = vm::deleteLocalModel,
                    onLoadActiveModel = vm::loadActiveModel,
                    onUnloadActiveModel = vm::unloadActiveModel,
                    onSaveWeights = vm::saveWeights,
                    onResetWeights = vm::resetWeights,
                    onSaveProfile = vm::saveProfileToBackend,
                    onClearChat = vm::clearChat,
                    modifier = Modifier.weight(1f),
                )
            }
        }

        SnackbarHost(
            hostState = snackbarHostState,
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .padding(bottom = 12.dp),
        )
    }
}
