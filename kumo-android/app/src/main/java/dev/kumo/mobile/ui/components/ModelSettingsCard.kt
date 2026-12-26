package dev.kumo.mobile.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.kumo.mobile.core.GgufStatus
import dev.kumo.mobile.core.LlmBackendMode
import dev.kumo.mobile.core.MobileSettings
import dev.kumo.mobile.llm.ModelCatalogEntry
import dev.kumo.mobile.llm.ModelFormat
import dev.kumo.mobile.llm.RECOMMENDED_MODELS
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
import java.io.File

@Composable
fun ModelSettingsCard(
    settings: MobileSettings,
    ggufStatus: GgufStatus,
    liteRtStatusLabel: String,
    localModels: List<java.io.File>,
    downloadingModelId: String?,
    downloadProgress: Float,
    hfToken: String,
    onHfTokenChange: (String) -> Unit,
    onUpdateSettings: (MobileSettings) -> Unit,
    onPickModelFile: (ModelFormat) -> Unit,
    onDownloadModel: (ModelCatalogEntry) -> Unit,
    onSelectLocalModel: (java.io.File) -> Unit,
    onDeleteLocalModel: (java.io.File) -> Unit,
    onLoadActiveModel: () -> Unit,
    onUnloadActiveModel: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val localFormat = when (settings.llmMode) {
        LlmBackendMode.LITE_RT_LM -> ModelFormat.LITERT_LM
        LlmBackendMode.EMBEDDED_GGUF -> ModelFormat.GGUF
        LlmBackendMode.REMOTE_OPEN_AI -> null
    }
    val matchingLocal = localModels.filter { file ->
        when (localFormat) {
            ModelFormat.LITERT_LM -> file.extension.equals("litertlm", true)
            ModelFormat.GGUF -> file.extension.equals("gguf", true)
            null -> false
        }
    }
    val catalog = RECOMMENDED_MODELS.filter { it.format == localFormat }

    GlassCard(modifier = modifier) {
        Column(
            modifier = Modifier.fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(
                text = "LLM Engine & Gemma 4 Models",
                color = KumoInk,
                fontWeight = FontWeight.Bold,
                fontSize = 18.sp,
            )

            SegmentedToggle(
                selected = settings.llmMode,
                options = listOf(
                    LlmBackendMode.LITE_RT_LM to "LiteRT-LM",
                    LlmBackendMode.EMBEDDED_GGUF to "Rust GGUF",
                    LlmBackendMode.REMOTE_OPEN_AI to "Remote",
                ),
                onSelect = { mode -> onUpdateSettings(settings.copy(llmMode = mode)) },
            )

            when (settings.llmMode) {
                LlmBackendMode.LITE_RT_LM -> {
                    Caption(
                        "Peak Gemma 4 E2B / E4B throughput: ~45-52 tok/s on GPU via LiteRT-LM delegate."
                    )
                    StatusBadge(liteRtStatusLabel)
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text("GPU acceleration", color = KumoInk, modifier = Modifier.weight(1f))
                        Switch(
                            checked = settings.liteRtUseGpu,
                            onCheckedChange = { onUpdateSettings(settings.copy(liteRtUseGpu = it)) },
                        )
                    }
                    PathLine(
                        settings.liteRtModelPath.ifBlank { matchingLocal.firstOrNull()?.absolutePath },
                        "No .litertlm model selected",
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedButton(onClick = { onPickModelFile(ModelFormat.LITERT_LM) }) {
                            Text("Pick .litertlm")
                        }
                        Button(onClick = onLoadActiveModel) { Text("Load") }
                        OutlinedButton(onClick = onUnloadActiveModel) { Text("Unload") }
                    }
                }

                LlmBackendMode.EMBEDDED_GGUF -> {
                    val ggufLabel = when {
                        ggufStatus.loaded && ggufStatus.compiledWithVulkan -> "Loaded (Vulkan GPU)"
                        ggufStatus.loaded -> "Loaded (ARM64 CPU)"
                        ggufStatus.compiledWithVulkan -> "Ready (Vulkan GPU enabled)"
                        ggufStatus.compiledWithGguf -> "Ready (CPU)"
                        else -> "GGUF not enabled"
                    }
                    StatusBadge(ggufLabel)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        NumberField(
                            value = settings.ggufContextSize,
                            label = "Context",
                            onValueChange = { onUpdateSettings(settings.copy(ggufContextSize = it)) },
                            modifier = Modifier.weight(1f),
                        )
                        NumberField(
                            value = settings.ggufGpuLayers,
                            label = "GPU layers",
                            onValueChange = { onUpdateSettings(settings.copy(ggufGpuLayers = it)) },
                            modifier = Modifier.weight(1f),
                        )
                        NumberField(
                            value = settings.ggufThreads,
                            label = "Threads",
                            onValueChange = { onUpdateSettings(settings.copy(ggufThreads = it)) },
                            modifier = Modifier.weight(1f),
                        )
                    }
                    PathLine(
                        settings.ggufModelPath.ifBlank { matchingLocal.firstOrNull()?.absolutePath },
                        "No .gguf model selected",
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedButton(onClick = { onPickModelFile(ModelFormat.GGUF) }) {
                            Text("Pick .gguf")
                        }
                        Button(onClick = onLoadActiveModel) { Text("Load") }
                        OutlinedButton(onClick = onUnloadActiveModel) { Text("Unload") }
                    }
                }

                LlmBackendMode.REMOTE_OPEN_AI -> {
                    OutlinedTextField(
                        value = settings.remoteBaseUrl,
                        onValueChange = { onUpdateSettings(settings.copy(remoteBaseUrl = it)) },
                        label = { Text("Base URL") },
                        placeholder = { Text("http://<host>:28477/v1") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                        colors = fieldColors(),
                    )
                    OutlinedTextField(
                        value = settings.remoteModel,
                        onValueChange = { onUpdateSettings(settings.copy(remoteModel = it)) },
                        label = { Text("Model name") },
                        placeholder = { Text("gemma4-26b") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                        colors = fieldColors(),
                    )
                    OutlinedTextField(
                        value = settings.remoteApiKey,
                        onValueChange = { onUpdateSettings(settings.copy(remoteApiKey = it)) },
                        label = { Text("API Key") },
                        singleLine = true,
                        visualTransformation = PasswordVisualTransformation(),
                        modifier = Modifier.fillMaxWidth(),
                        colors = fieldColors(),
                    )
                }
            }

            if (localFormat != null) {
                OutlinedTextField(
                    value = hfToken,
                    onValueChange = onHfTokenChange,
                    label = { Text("Hugging Face Token (optional)") },
                    placeholder = { Text("hf_… for gated Gemma 4 downloads") },
                    singleLine = true,
                    visualTransformation = PasswordVisualTransformation(),
                    modifier = Modifier.fillMaxWidth(),
                    colors = fieldColors(),
                )

                catalog.forEach { entry ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 2.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(entry.displayName, color = KumoInk, fontWeight = FontWeight.SemiBold)
                            Text(entry.summary, color = KumoDeep, fontSize = 12.sp)
                            Text(
                                "${entry.approxSizeMb} MB · ${entry.fileName}",
                                color = KumoSky,
                                fontSize = 11.sp,
                            )
                        }
                        Spacer(Modifier.width(8.dp))
                        if (downloadingModelId == entry.id) {
                            LinearProgressIndicator(
                                progress = { downloadProgress },
                                modifier = Modifier.width(96.dp),
                            )
                        } else {
                            Button(
                                onClick = { onDownloadModel(entry) },
                                colors = ButtonDefaults.buttonColors(containerColor = KumoSky),
                            ) { Text("Download") }
                        }
                    }
                }

                if (matchingLocal.isNotEmpty()) {
                    Text("Downloaded models", color = KumoInk, fontWeight = FontWeight.SemiBold)
                    matchingLocal.forEach { file ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = file.name,
                                color = KumoDeep,
                                fontSize = 12.sp,
                                modifier = Modifier.weight(1f),
                            )
                            OutlinedButton(onClick = { onSelectLocalModel(file) }) { Text("Use") }
                            IconButton(onClick = { onDeleteLocalModel(file) }) {
                                Icon(Icons.Filled.Delete, contentDescription = "Delete", tint = KumoDanger)
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun Caption(text: String) {
    Text(text, color = KumoDeep, fontSize = 12.sp)
}

@Composable
private fun StatusBadge(label: String) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text("Status", color = KumoInk, modifier = Modifier.weight(1f))
        Text(
            text = label,
            color = KumoBlack,
            fontSize = 12.sp,
            modifier = Modifier
                .background(KumoMint, RoundedCornerShape(12.dp))
                .padding(horizontal = 10.dp, vertical = 4.dp),
        )
    }
}

@Composable
private fun PathLine(path: String?, placeholder: String) {
    Text(
        text = path ?: placeholder,
        color = if (path == null) KumoDeep else KumoSky,
        fontSize = 11.sp,
        maxLines = 2,
    )
}

@Composable
private fun NumberField(
    value: Int,
    label: String,
    onValueChange: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    OutlinedTextField(
        value = value.toString(),
        onValueChange = { raw -> onValueChange(raw.filter { it.isDigit() }.toIntOrNull() ?: 0) },
        label = { Text(label, fontSize = 11.sp) },
        singleLine = true,
        modifier = modifier,
        colors = fieldColors(),
    )
}

@Composable
private fun fieldColors() = OutlinedTextFieldDefaults.colors(
    focusedTextColor = KumoInk,
    unfocusedTextColor = KumoDeep,
    focusedContainerColor = KumoGlassInput,
    unfocusedContainerColor = KumoGlassInput,
    focusedBorderColor = KumoSky,
    unfocusedBorderColor = KumoGlassBorder,
    focusedLabelColor = KumoSky,
    unfocusedLabelColor = KumoDeep,
)
