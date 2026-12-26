package dev.kumo.mobile.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.kumo.mobile.core.*
import dev.kumo.mobile.llm.*
import dev.kumo.mobile.ui.components.GlassCard
import dev.kumo.mobile.ui.components.ModelSettingsCard
import dev.kumo.mobile.ui.components.WeightsSettingsCard
import dev.kumo.mobile.ui.theme.*
import java.io.File

private val FieldFill = Color.White.copy(alpha = 0.90f)

@Composable
private fun fieldColors() = TextFieldDefaults.colors(
    focusedTextColor = KumoInk,
    unfocusedTextColor = KumoInk,
    disabledTextColor = KumoInk.copy(alpha = 0.60f),
    focusedContainerColor = FieldFill,
    unfocusedContainerColor = FieldFill,
    disabledContainerColor = FieldFill,
    focusedLabelColor = KumoDeep,
    unfocusedLabelColor = KumoInk.copy(alpha = 0.72f),
    focusedPlaceholderColor = KumoInk.copy(alpha = 0.72f),
    unfocusedPlaceholderColor = KumoInk.copy(alpha = 0.72f),
    cursorColor = KumoDeep,
    focusedIndicatorColor = KumoDeep,
    unfocusedIndicatorColor = KumoInk.copy(alpha = 0.35f),
)

@Composable
private fun CardTitle(text: String, subtitle: String? = null) {
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(
            text = text,
            color = KumoInk,
            fontSize = 18.sp,
            fontWeight = FontWeight.Bold,
        )
        if (subtitle != null) {
            Text(
                text = subtitle,
                color = KumoInk.copy(alpha = 0.72f),
                fontSize = 12.sp,
            )
        }
    }
}

@Composable
private fun SolidButton(
    text: String,
    container: Color,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Button(
        onClick = onClick,
        modifier = modifier.fillMaxWidth().height(44.dp),
        shape = RoundedCornerShape(12.dp),
        colors = ButtonDefaults.buttonColors(containerColor = container, contentColor = Color.White),
    ) {
        Text(text = text, color = Color.White, fontWeight = FontWeight.SemiBold, fontSize = 14.sp)
    }
}

@Composable
private fun WeightRow(
    label: String,
    value: String,
    keyboardType: KeyboardType,
    onValueChange: (String) -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text(
            text = label,
            color = KumoInk,
            fontSize = 13.sp,
            fontWeight = FontWeight.Medium,
            modifier = Modifier.weight(1f),
        )
        OutlinedTextField(
            value = value,
            onValueChange = onValueChange,
            modifier = Modifier.width(104.dp),
            singleLine = true,
            textStyle = LocalTextStyle.current.copy(color = KumoInk, fontSize = 13.sp),
            keyboardOptions = KeyboardOptions(keyboardType = keyboardType, imeAction = ImeAction.Next),
            colors = fieldColors(),
            shape = RoundedCornerShape(10.dp),
        )
    }
}

@Composable
fun SettingsScreen(
    settings: MobileSettings,
    weights: UserWeights,
    isConnected: Boolean,
    ggufStatus: GgufStatus,
    liteRtStatusLabel: String,
    localModels: List<File>,
    downloadingModelId: String?,
    downloadProgress: Float,
    hfToken: String,
    feedbackMessage: String?,
    onHfTokenChange: (String) -> Unit,
    onUpdateSettings: (MobileSettings) -> Unit,
    onTestAndSyncBackend: () -> Unit,
    onPickModelFile: (ModelFormat) -> Unit,
    onDownloadModel: (ModelCatalogEntry) -> Unit,
    onSelectLocalModel: (File) -> Unit,
    onDeleteLocalModel: (File) -> Unit,
    onLoadActiveModel: () -> Unit,
    onUnloadActiveModel: () -> Unit,
    onSaveWeights: (UserWeights) -> Unit,
    onResetWeights: () -> Unit,
    onSaveProfile: () -> Unit,
    onClearChat: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(vertical = 4.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        if (feedbackMessage != null) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(Color.White.copy(alpha = 0.90f), RoundedCornerShape(12.dp))
                    .padding(horizontal = 14.dp, vertical = 10.dp),
            ) {
                Text(
                    text = feedbackMessage,
                    color = KumoInk,
                    fontWeight = FontWeight.Bold,
                    fontSize = 13.sp,
                )
            }
        }

        GlassCard {
            CardTitle("Go Backend Connection")
            Spacer(Modifier.height(8.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = if (isConnected) "Connected" else "Offline",
                    color = Color.White,
                    fontWeight = FontWeight.Bold,
                    fontSize = 12.sp,
                    modifier = Modifier
                        .background(
                            if (isConnected) KumoMint else KumoDanger,
                            RoundedCornerShape(50),
                        )
                        .padding(horizontal = 12.dp, vertical = 5.dp),
                )
            }
            Spacer(Modifier.height(10.dp))
            OutlinedTextField(
                value = settings.backendUrl,
                onValueChange = { onUpdateSettings(settings.copy(backendUrl = it)) },
                label = { Text("Backend URL") },
                modifier = Modifier.fillMaxWidth(),
                singleLine = true,
                textStyle = LocalTextStyle.current.copy(color = KumoInk, fontSize = 14.sp),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Done),
                colors = fieldColors(),
                shape = RoundedCornerShape(12.dp),
            )
            Spacer(Modifier.height(10.dp))
            SolidButton(text = "Test & Sync", container = KumoDeep, onClick = onTestAndSyncBackend)
        }

        GlassCard {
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
        }

        GlassCard {
            CardTitle("Synced Prompts & Context", "Synced across Desktop & Android")
            Spacer(Modifier.height(10.dp))
            OutlinedTextField(
                value = settings.profile.description,
                onValueChange = {
                    onUpdateSettings(settings.copy(profile = settings.profile.copy(description = it)))
                },
                label = { Text("Profile & Priorities") },
                modifier = Modifier.fillMaxWidth(),
                minLines = 3,
                textStyle = LocalTextStyle.current.copy(color = KumoInk, fontSize = 14.sp),
                colors = fieldColors(),
                shape = RoundedCornerShape(12.dp),
            )
            Spacer(Modifier.height(10.dp))
            OutlinedTextField(
                value = settings.profile.systemPromptExtra,
                onValueChange = {
                    onUpdateSettings(settings.copy(profile = settings.profile.copy(systemPromptExtra = it)))
                },
                label = { Text("Extra System Prompt") },
                modifier = Modifier.fillMaxWidth(),
                minLines = 3,
                textStyle = LocalTextStyle.current.copy(color = KumoInk, fontSize = 14.sp),
                colors = fieldColors(),
                shape = RoundedCornerShape(12.dp),
            )
            Spacer(Modifier.height(12.dp))
            WeightRow(
                label = "Context past days",
                value = settings.profile.contextPastDays.toString(),
                keyboardType = KeyboardType.Number,
                onValueChange = { v ->
                    onUpdateSettings(settings.copy(profile = settings.profile.copy(contextPastDays = v.toIntOrNull()?.coerceIn(1, 30) ?: settings.profile.contextPastDays)))
                },
            )
            Spacer(Modifier.height(8.dp))
            WeightRow(
                label = "Context future days",
                value = settings.profile.contextFutureDays.toString(),
                keyboardType = KeyboardType.Number,
                onValueChange = { v ->
                    onUpdateSettings(settings.copy(profile = settings.profile.copy(contextFutureDays = v.toIntOrNull()?.coerceIn(1, 90) ?: settings.profile.contextFutureDays)))
                },
            )
            Spacer(Modifier.height(8.dp))
            WeightRow(
                label = "Temperature",
                value = settings.profile.temperature.toString(),
                keyboardType = KeyboardType.Decimal,
                onValueChange = { v ->
                    onUpdateSettings(settings.copy(profile = settings.profile.copy(temperature = v.toFloatOrNull()?.coerceIn(0f, 2f) ?: settings.profile.temperature)))
                },
            )
            Spacer(Modifier.height(8.dp))
            WeightRow(
                label = "Max tokens",
                value = settings.profile.maxTokens.toString(),
                keyboardType = KeyboardType.Number,
                onValueChange = { v ->
                    onUpdateSettings(settings.copy(profile = settings.profile.copy(maxTokens = v.toIntOrNull()?.coerceIn(128, 8192) ?: settings.profile.maxTokens)))
                },
            )
            Spacer(Modifier.height(10.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = "Auto-sync on open",
                    color = KumoInk,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Medium,
                    modifier = Modifier.weight(1f),
                )
                Switch(
                    checked = settings.profile.autoSyncOnOpen,
                    onCheckedChange = {
                        onUpdateSettings(settings.copy(profile = settings.profile.copy(autoSyncOnOpen = it)))
                    },
                    colors = SwitchDefaults.colors(
                        checkedThumbColor = Color.White,
                        checkedTrackColor = KumoDeep,
                        uncheckedThumbColor = Color.White,
                        uncheckedTrackColor = KumoInk.copy(alpha = 0.35f),
                        uncheckedBorderColor = KumoInk.copy(alpha = 0.5f),
                    ),
                )
            }
            Spacer(Modifier.height(10.dp))
            OutlinedTextField(
                value = settings.gmail.accessToken,
                onValueChange = {
                    onUpdateSettings(settings.copy(gmail = settings.gmail.copy(accessToken = it)))
                },
                label = { Text("Gmail access token (optional)") },
                modifier = Modifier.fillMaxWidth(),
                singleLine = true,
                visualTransformation = PasswordVisualTransformation(),
                textStyle = LocalTextStyle.current.copy(color = KumoInk, fontSize = 14.sp),
                colors = fieldColors(),
                shape = RoundedCornerShape(12.dp),
            )
            Spacer(Modifier.height(12.dp))
            SolidButton(text = "Save & Sync Profile", container = KumoDeep, onClick = onSaveProfile)
            Spacer(Modifier.height(8.dp))
            SolidButton(text = "Clear Chat", container = KumoDanger, onClick = onClearChat)
        }

        GlassCard {
            WeightsSettingsCard(
                weights = weights,
                onSaveWeights = onSaveWeights,
                onResetWeights = onResetWeights,
            )
        }
    }
}
