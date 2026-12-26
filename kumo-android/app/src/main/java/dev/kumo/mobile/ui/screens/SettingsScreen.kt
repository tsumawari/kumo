package dev.kumo.mobile.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.kumo.mobile.core.GgufStatus
import dev.kumo.mobile.core.MobileSettings
import dev.kumo.mobile.core.UserWeights
import dev.kumo.mobile.llm.ModelCatalogEntry
import dev.kumo.mobile.llm.ModelFormat
import dev.kumo.mobile.ui.components.GlassCard
import dev.kumo.mobile.ui.components.ModelSettingsCard
import dev.kumo.mobile.ui.theme.KumoBlack
import dev.kumo.mobile.ui.theme.KumoCloud
import dev.kumo.mobile.ui.theme.KumoDanger
import dev.kumo.mobile.ui.theme.KumoDeep
import dev.kumo.mobile.ui.theme.KumoGlassBorder
import dev.kumo.mobile.ui.theme.KumoGlassCard
import dev.kumo.mobile.ui.theme.KumoGlassInput
import dev.kumo.mobile.ui.theme.KumoInk
import dev.kumo.mobile.ui.theme.KumoMint
import dev.kumo.mobile.ui.theme.KumoSendButtonBrush
import dev.kumo.mobile.ui.theme.KumoSky

@Composable
fun SettingsScreen(
    settings: MobileSettings,
    weights: UserWeights,
    isConnected: Boolean,
    ggufStatus: GgufStatus,
    liteRtStatusLabel: String,
    localModels: List<java.io.File>,
    downloadingModelId: String?,
    downloadProgress: Float,
    hfToken: String,
    feedbackMessage: String?,
    onHfTokenChange: (String) -> Unit,
    onUpdateSettings: (MobileSettings) -> Unit,
    onTestAndSyncBackend: () -> Unit,
    onPickModelFile: (ModelFormat) -> Unit,
    onDownloadModel: (ModelCatalogEntry) -> Unit,
    onSelectLocalModel: (java.io.File) -> Unit,
    onDeleteLocalModel: (java.io.File) -> Unit,
    onLoadActiveModel: () -> Unit,
    onUnloadActiveModel: () -> Unit,
    onSaveWeights: (UserWeights) -> Unit,
    onResetWeights: () -> Unit,
    onSaveProfile: () -> Unit,
    onClearChat: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var localWeights by remember(weights) { mutableStateOf(weights) }
    LaunchedEffect(weights) { localWeights = weights }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        // 1) Go Backend Connection
        GlassCard {
            Text("Go Backend Connection", color = KumoInk, fontWeight = FontWeight.Bold, fontSize = 16.sp)
            Spacer(Modifier.height(8.dp))
            OutlinedTextField(
                value = settings.backendUrl,
                onValueChange = { onUpdateSettings(settings.copy(backendUrl = it)) },
                modifier = Modifier.fillMaxWidth(),
                label = { Text("Backend URL", color = KumoInk.copy(alpha = 0.7f)) },
                placeholder = { Text("http://<lan-or-tailscale-ip>:47821", color = KumoInk.copy(alpha = 0.5f)) },
                singleLine = true,
                shape = RoundedCornerShape(14.dp),
                colors = fieldColors(),
            )
            Spacer(Modifier.height(10.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                StatusBadge(connected = isConnected)
                Spacer(Modifier.width(10.dp))
                PillButton(label = "Test & Sync", onClick = onTestAndSyncBackend)
            }
        }

        // 2) Model & engine configuration
        ModelSettingsCard(
            settings = settings,
            ggufStatus = ggufStatus,
            liteRtStatusLabel = liteRtStatusLabel,
            localModels = localModels,
            downloadingModelId = downloadingModelId,
            downloadProgress = downloadProgress,
            hfToken = hfToken,
            onHfTokenChange = onHfTokenChange,
            onUpdateSettings = onUpdateSettings,
            onPickModelFile = onPickModelFile,
            onDownloadModel = onDownloadModel,
            onSelectLocalModel = onSelectLocalModel,
            onDeleteLocalModel = onDeleteLocalModel,
            onLoadActiveModel = onLoadActiveModel,
            onUnloadActiveModel = onUnloadActiveModel,
        )

        // 3) Assistant Profile, Context & Gmail
        GlassCard {
            Text("Assistant Profile, Context & Gmail", color = KumoInk, fontWeight = FontWeight.Bold, fontSize = 16.sp)
            Spacer(Modifier.height(8.dp))
            OutlinedTextField(
                value = settings.profile.description,
                onValueChange = { onUpdateSettings(settings.copy(profile = settings.profile.copy(description = it))) },
                modifier = Modifier.fillMaxWidth(),
                label = { Text("Profile description", color = KumoInk.copy(alpha = 0.7f)) },
                minLines = 2,
                maxLines = 4,
                shape = RoundedCornerShape(14.dp),
                colors = fieldColors(),
            )
            Spacer(Modifier.height(10.dp))
            OutlinedTextField(
                value = settings.profile.systemPromptExtra,
                onValueChange = { onUpdateSettings(settings.copy(profile = settings.profile.copy(systemPromptExtra = it))) },
                modifier = Modifier.fillMaxWidth(),
                label = { Text("Extra system prompt", color = KumoInk.copy(alpha = 0.7f)) },
                minLines = 3,
                maxLines = 6,
                shape = RoundedCornerShape(14.dp),
                colors = fieldColors(),
            )
            Spacer(Modifier.height(12.dp))
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                NumberField(
                    label = "Past days",
                    value = settings.profile.contextPastDays,
                    onCommit = { onUpdateSettings(settings.copy(profile = settings.profile.copy(contextPastDays = it.toInt().coerceIn(1, 30)))) },
                    modifier = Modifier.weight(1f),
                )
                NumberField(
                    label = "Future days",
                    value = settings.profile.contextFutureDays,
                    onCommit = { onUpdateSettings(settings.copy(profile = settings.profile.copy(contextFutureDays = it.toInt().coerceIn(1, 90)))) },
                    modifier = Modifier.weight(1f),
                )
            }
            Spacer(Modifier.height(8.dp))
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                NumberField(
                    label = "Temperature",
                    value = settings.profile.temperature,
                    onCommit = { onUpdateSettings(settings.copy(profile = settings.profile.copy(temperature = it.toFloat().coerceIn(0f, 2f)))) },
                    modifier = Modifier.weight(1f),
                )
                NumberField(
                    label = "Max tokens",
                    value = settings.profile.maxTokens,
                    onCommit = { onUpdateSettings(settings.copy(profile = settings.profile.copy(maxTokens = it.toInt().coerceIn(128, 8192)))) },
                    modifier = Modifier.weight(1f),
                )
            }
            Spacer(Modifier.height(12.dp))
            OutlinedTextField(
                value = settings.gmail.accessToken,
                onValueChange = { onUpdateSettings(settings.copy(gmail = settings.gmail.copy(accessToken = it))) },
                modifier = Modifier.fillMaxWidth(),
                label = { Text("Gmail access token (optional)", color = KumoInk.copy(alpha = 0.7f)) },
                singleLine = true,
                shape = RoundedCornerShape(14.dp),
                colors = fieldColors(),
            )
            Spacer(Modifier.height(12.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                PillButton(label = "Save & Sync Profile", onClick = onSaveProfile)
                PillButton(label = "Clear Chat", onClick = onClearChat, danger = true)
            }
        }

        // 4) Backend Gate & Priority Weights
        GlassCard {
            Text("Backend Gate & Priority Weights", color = KumoInk, fontWeight = FontWeight.Bold, fontSize = 16.sp)
            Spacer(Modifier.height(8.dp))
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                WeightRow(
                    leftLabel = "Importance weight",
                    leftValue = localWeights.importanceWeight,
                    rightLabel = "Time-of-work weight",
                    rightValue = localWeights.timeOfWorkWeight,
                    onLeft = { localWeights = localWeights.copy(importanceWeight = it) },
                    onRight = { localWeights = localWeights.copy(timeOfWorkWeight = it) },
                )
                WeightRow(
                    leftLabel = "Deadline weight",
                    leftValue = localWeights.deadlineWeight,
                    rightLabel = "Threshold work",
                    rightValue = localWeights.threshWork,
                    onLeft = { localWeights = localWeights.copy(deadlineWeight = it) },
                    onRight = { localWeights = localWeights.copy(threshWork = it) },
                )
                WeightRow(
                    leftLabel = "Importance exponent",
                    leftValue = localWeights.importanceExponent,
                    rightLabel = "Pressure component",
                    rightValue = localWeights.pressureComponent,
                    onLeft = { localWeights = localWeights.copy(importanceExponent = it) },
                    onRight = { localWeights = localWeights.copy(pressureComponent = it) },
                )
                WeightRow(
                    leftLabel = "Deadline buffer",
                    leftValue = localWeights.deadlineBuffer,
                    rightLabel = "Enjoyment weight",
                    rightValue = localWeights.enjoymentWeight,
                    onLeft = { localWeights = localWeights.copy(deadlineBuffer = it) },
                    onRight = { localWeights = localWeights.copy(enjoymentWeight = it) },
                )
                WeightRow(
                    leftLabel = "Slack deadline weight",
                    leftValue = localWeights.slackDeadlineWeight,
                    rightLabel = "Deadline cap",
                    rightValue = localWeights.deadlineCap,
                    onLeft = { localWeights = localWeights.copy(slackDeadlineWeight = it) },
                    onRight = { localWeights = localWeights.copy(deadlineCap = it) },
                )
            }
            Spacer(Modifier.height(12.dp))
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                GradientButton(label = "Save & Recalculate", onClick = { onSaveWeights(localWeights) }, modifier = Modifier.weight(1f))
                PillButton(label = "Reset Defaults", onClick = onResetWeights, modifier = Modifier.weight(1f))
            }
            feedbackMessage?.let { message ->
                Spacer(Modifier.height(10.dp))
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(12.dp))
                        .background(KumoGlassInput)
                        .border(1.dp, KumoGlassBorder, RoundedCornerShape(12.dp))
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                ) {
                    Text(
                        text = message,
                        color = KumoCloud,
                        fontSize = 13.sp,
                        modifier = Modifier.fillMaxWidth(),
                        textAlign = TextAlign.Start,
                    )
                }
            }
        }

        Spacer(Modifier.height(8.dp))
    }
}

@Composable
private fun StatusBadge(connected: Boolean) {
    val color = if (connected) KumoMint else KumoDanger
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(50))
            .background(color.copy(alpha = 0.18f))
            .border(1.dp, color.copy(alpha = 0.55f), RoundedCornerShape(50))
            .padding(horizontal = 14.dp, vertical = 8.dp),
    ) {
        Text(
            text = if (connected) "Connected" else "Offline",
            color = color,
            fontSize = 13.sp,
            fontWeight = FontWeight.SemiBold,
        )
    }
}

@Composable
private fun PillButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    danger: Boolean = false,
) {
    val accent = if (danger) KumoDanger else KumoSky
    Box(
        modifier = modifier
            .clip(RoundedCornerShape(50))
            .background(KumoGlassInput)
            .border(1.dp, accent.copy(alpha = 0.55f), RoundedCornerShape(50))
            .clickable(onClick = onClick)
            .padding(horizontal = 18.dp, vertical = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            color = accent,
            fontSize = 13.sp,
            fontWeight = FontWeight.SemiBold,
            textAlign = TextAlign.Center,
        )
    }
}

@Composable
private fun GradientButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier = modifier
            .clip(RoundedCornerShape(50))
            .background(brush = KumoSendButtonBrush)
            .clickable(onClick = onClick)
            .padding(horizontal = 18.dp, vertical = 11.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            color = KumoBlack,
            fontSize = 13.sp,
            fontWeight = FontWeight.Bold,
            textAlign = TextAlign.Center,
        )
    }
}

@Composable
private fun WeightRow(
    leftLabel: String,
    leftValue: Double,
    rightLabel: String,
    rightValue: Double,
    onLeft: (Double) -> Unit,
    onRight: (Double) -> Unit,
) {
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        NumberField(label = leftLabel, value = leftValue, onCommit = onLeft, modifier = Modifier.weight(1f))
        NumberField(label = rightLabel, value = rightValue, onCommit = onRight, modifier = Modifier.weight(1f))
    }
}

@Composable
private fun <T : Number> NumberField(
    label: String,
    value: T,
    onCommit: (Double) -> Unit,
    modifier: Modifier = Modifier,
) {
    var text by remember(value) { mutableStateOf(value.toString()) }
    OutlinedTextField(
        value = text,
        onValueChange = { raw ->
            text = raw
            raw.toDoubleOrNull()?.let(onCommit)
        },
        modifier = modifier,
        label = { Text(label, color = KumoCloud.copy(alpha = 0.7f), fontSize = 12.sp) },
        singleLine = true,
        textStyle = MaterialTheme.typography.bodyMedium.copy(fontSize = 14.sp),
        shape = RoundedCornerShape(12.dp),
        colors = fieldColors(),
    )
}

@Composable
private fun fieldColors() = OutlinedTextFieldDefaults.colors(
    focusedTextColor = KumoCloud,
    unfocusedTextColor = KumoCloud,
    focusedContainerColor = KumoGlassInput,
    unfocusedContainerColor = KumoGlassInput,
    focusedBorderColor = KumoSky,
    unfocusedBorderColor = KumoGlassBorder,
    cursorColor = KumoMint,
    focusedLabelColor = KumoSky,
    unfocusedLabelColor = KumoInk,
)
