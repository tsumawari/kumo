package dev.kumo.mobile.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.kumo.mobile.core.GgufStatus
import dev.kumo.mobile.core.LlmBackendMode
import dev.kumo.mobile.core.MobileSettings
import dev.kumo.mobile.llm.ModelCatalogEntry
import dev.kumo.mobile.llm.ModelFormat
import dev.kumo.mobile.llm.RECOMMENDED_MODELS
import dev.kumo.mobile.ui.theme.KumoCloud
import dev.kumo.mobile.ui.theme.KumoDanger
import dev.kumo.mobile.ui.theme.KumoDeep
import dev.kumo.mobile.ui.theme.KumoInk
import dev.kumo.mobile.ui.theme.KumoMint
import java.io.File

@Composable
fun ModelSettingsCard(
    settings: MobileSettings,
    ggufStatus: GgufStatus,
    liteRtStatusLabel: String,
    localModels: List<File>,
    downloadingModelId: String?,
    downloadProgress: Float,
    hfToken: String,
    onHfTokenChange: (String) -> Unit,
    onUpdateSettings: (MobileSettings) -> Unit,
    onPickModelFile: (ModelFormat) -> Unit,
    onDownloadModel: (ModelCatalogEntry) -> Unit,
    onSelectLocalModel: (File) -> Unit,
    onDeleteLocalModel: (File) -> Unit,
    onLoadActiveModel: () -> Unit,
    onUnloadActiveModel: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val isLocal = settings.llmMode == LlmBackendMode.LITE_RT_LM ||
        settings.llmMode == LlmBackendMode.EMBEDDED_GGUF
    val activePath = when (settings.llmMode) {
        LlmBackendMode.LITE_RT_LM -> settings.liteRtModelPath
        LlmBackendMode.EMBEDDED_GGUF -> settings.ggufModelPath
        LlmBackendMode.REMOTE_OPEN_AI -> settings.remoteModel
    }
    val statusText = when (settings.llmMode) {
        LlmBackendMode.LITE_RT_LM -> liteRtStatusLabel
        LlmBackendMode.EMBEDDED_GGUF -> if (ggufStatus.loaded) "GGUF model loaded" else "GGUF not loaded"
        LlmBackendMode.REMOTE_OPEN_AI -> if (settings.remoteBaseUrl.isBlank()) "Remote not configured" else "Remote endpoint"
    }

    GlassCard(modifier = modifier, contentPadding = PaddingValues(14.dp)) {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(
                text = "Model settings",
                color = KumoInk,
                fontSize = 18.sp,
                fontWeight = FontWeight.Bold,
            )

            SegmentedToggle(
                options = listOf(
                    LlmBackendMode.LITE_RT_LM to "LiteRT",
                    LlmBackendMode.EMBEDDED_GGUF to "GGUF",
                    LlmBackendMode.REMOTE_OPEN_AI to "Remote",
                ),
                selected = settings.llmMode,
                onSelect = { onUpdateSettings(settings.copy(llmMode = it)) },
                modifier = Modifier.fillMaxWidth(),
                fillWidth = true,
            )

            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(12.dp))
                    .background(KumoDeep)
                    .padding(horizontal = 12.dp, vertical = 8.dp),
            ) {
                Text(text = statusText, color = KumoCloud, fontSize = 13.sp)
            }

            when (settings.llmMode) {
                LlmBackendMode.LITE_RT_LM -> {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "GPU acceleration",
                            color = KumoInk,
                            fontSize = 14.sp,
                            modifier = Modifier.weight(1f),
                        )
                        Switch(
                            checked = settings.liteRtUseGpu,
                            onCheckedChange = { onUpdateSettings(settings.copy(liteRtUseGpu = it)) },
                        )
                    }
                    ActivePathSubCard(path = activePath)
                    SecondaryButton(
                        label = "Pick .litertlm file",
                        onClick = { onPickModelFile(ModelFormat.LITERT_LM) },
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                LlmBackendMode.EMBEDDED_GGUF -> {
                    SettingRow(
                        label = "Context tokens",
                        value = settings.ggufContextSize.toString(),
                        onValueChange = { raw ->
                            val parsed = raw.filter { it.isDigit() }.toIntOrNull() ?: 512
                            onUpdateSettings(settings.copy(ggufContextSize = parsed.coerceIn(256, 32768)))
                        },
                        keyboardType = KeyboardType.Number,
                    )
                    SettingRow(
                        label = "GPU layers",
                        value = settings.ggufGpuLayers.toString(),
                        onValueChange = { raw ->
                            val parsed = raw.filter { it.isDigit() }.toIntOrNull() ?: 0
                            onUpdateSettings(settings.copy(ggufGpuLayers = parsed.coerceIn(0, 200)))
                        },
                        keyboardType = KeyboardType.Number,
                    )
                    SettingRow(
                        label = "CPU threads",
                        value = settings.ggufThreads.toString(),
                        onValueChange = { raw ->
                            val parsed = raw.filter { it.isDigit() }.toIntOrNull() ?: 4
                            onUpdateSettings(settings.copy(ggufThreads = parsed.coerceIn(1, 32)))
                        },
                        keyboardType = KeyboardType.Number,
                    )
                    ActivePathSubCard(path = activePath)
                    SecondaryButton(
                        label = "Pick .gguf file",
                        onClick = { onPickModelFile(ModelFormat.GGUF) },
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                LlmBackendMode.REMOTE_OPEN_AI -> {
                    OutlinedTextField(
                        value = settings.remoteBaseUrl,
                        onValueChange = { onUpdateSettings(settings.copy(remoteBaseUrl = it)) },
                        label = { Text("Base URL", color = KumoInk.copy(alpha = 0.75f)) },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = settings.remoteModel,
                        onValueChange = { onUpdateSettings(settings.copy(remoteModel = it)) },
                        label = { Text("Model name", color = KumoInk.copy(alpha = 0.75f)) },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = settings.remoteApiKey,
                        onValueChange = { onUpdateSettings(settings.copy(remoteApiKey = it)) },
                        label = { Text("API Key", color = KumoInk.copy(alpha = 0.75f)) },
                        singleLine = true,
                        visualTransformation = PasswordVisualTransformation(),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(12.dp))
                        .background(KumoDeep)
                        .clickable { onLoadActiveModel() }
                        .padding(vertical = 11.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text("Load", color = KumoCloud, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                }
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(12.dp))
                        .background(Color.White.copy(alpha = 0.90f))
                        .clickable { onUnloadActiveModel() }
                        .padding(vertical = 11.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text("Unload", color = KumoInk, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                }
            }

            if (isLocal) {
                OutlinedTextField(
                    value = hfToken,
                    onValueChange = onHfTokenChange,
                    label = { Text("Hugging Face Token (optional)", color = KumoInk.copy(alpha = 0.75f)) },
                    singleLine = true,
                    visualTransformation = PasswordVisualTransformation(),
                    modifier = Modifier.fillMaxWidth(),
                )

                Text(
                    text = "Recommended Gemma 4 Models",
                    color = KumoInk,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.Bold,
                )
                RECOMMENDED_MODELS.forEach { entry ->
                    val busy = downloadingModelId == entry.id
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(14.dp))
                            .background(Color.White.copy(alpha = 0.62f))
                            .padding(12.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Text(
                            text = entry.displayName,
                            color = KumoInk,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Bold,
                        )
                        Text(
                            text = entry.summary,
                            color = KumoInk.copy(alpha = 0.75f),
                            fontSize = 12.sp,
                        )
                        Text(
                            text = "~${entry.approxSizeMb} MB",
                            color = KumoInk.copy(alpha = 0.75f),
                            fontSize = 12.sp,
                        )
                        if (busy) {
                            LinearProgressIndicator(
                                progress = { downloadProgress },
                                modifier = Modifier.fillMaxWidth(),
                            )
                        } else {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(KumoDeep)
                                    .clickable { onDownloadModel(entry) }
                                    .padding(vertical = 10.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    "Download",
                                    color = KumoCloud,
                                    fontSize = 13.sp,
                                    fontWeight = FontWeight.SemiBold,
                                )
                            }
                        }
                    }
                }

                if (localModels.isNotEmpty()) {
                    Text(
                        text = "Downloaded on Device",
                        color = KumoInk,
                        fontSize = 15.sp,
                        fontWeight = FontWeight.Bold,
                    )
                    localModels.forEach { file ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(14.dp))
                                .background(Color.White.copy(alpha = 0.62f))
                                .padding(12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = file.name,
                                color = KumoInk,
                                fontSize = 13.sp,
                                modifier = Modifier.weight(1f),
                            )
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(10.dp))
                                    .background(KumoDeep)
                                    .clickable { onSelectLocalModel(file) }
                                    .padding(horizontal = 14.dp, vertical = 7.dp),
                            ) {
                                Text("Use", color = KumoCloud, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                            }
                            Spacer(modifier = Modifier.width(6.dp))
                            IconButton(
                                onClick = { onDeleteLocalModel(file) },
                                modifier = Modifier.size(34.dp),
                            ) {
                                Icon(
                                    imageVector = Icons.Filled.Delete,
                                    contentDescription = "Delete ${file.name}",
                                    tint = KumoDanger,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ActivePathSubCard(path: String) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(Color.White.copy(alpha = 0.62f))
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Text(
            text = "Active model path",
            color = KumoInk.copy(alpha = 0.75f),
            fontSize = 12.sp,
        )
        Text(
            text = path.ifBlank { "No model selected" },
            color = KumoInk,
            fontSize = 13.sp,
        )
    }
}

@Composable
private fun SettingRow(
    label: String,
    value: String,
    onValueChange: (String) -> Unit,
    keyboardType: KeyboardType,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text(
            text = label,
            color = KumoInk,
            fontSize = 14.sp,
            modifier = Modifier.weight(1f),
        )
        OutlinedTextField(
            value = value,
            onValueChange = onValueChange,
            singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = keyboardType),
            modifier = Modifier.width(110.dp),
        )
    }
}

@Composable
private fun SecondaryButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier = modifier
            .clip(RoundedCornerShape(12.dp))
            .background(Color.White.copy(alpha = 0.90f))
            .clickable { onClick() }
            .padding(vertical = 11.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(label, color = KumoInk, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
    }
}
