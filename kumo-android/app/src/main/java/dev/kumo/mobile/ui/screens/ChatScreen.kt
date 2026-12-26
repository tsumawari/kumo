package dev.kumo.mobile.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.kumo.mobile.core.AttachedPdf
import dev.kumo.mobile.core.ChatUiMessage
import dev.kumo.mobile.core.ProposalDto
import dev.kumo.mobile.ui.components.KumoLogo
import dev.kumo.mobile.ui.components.ProposalCard
import dev.kumo.mobile.ui.components.ProposalQueueBanner
import dev.kumo.mobile.ui.theme.KumoBlack
import dev.kumo.mobile.ui.theme.KumoCloud
import dev.kumo.mobile.ui.theme.KumoDeep
import dev.kumo.mobile.ui.theme.KumoGlassBorder
import dev.kumo.mobile.ui.theme.KumoGlassCard
import dev.kumo.mobile.ui.theme.KumoGlassInput
import dev.kumo.mobile.ui.theme.KumoGlassSubtle
import dev.kumo.mobile.ui.theme.KumoInk
import dev.kumo.mobile.ui.theme.KumoSendButtonBrush
import dev.kumo.mobile.ui.theme.KumoSky

private val BubbleShapeKumo = RoundedCornerShape(18.dp, 18.dp, 18.dp, 6.dp)
private val BubbleShapeUser = RoundedCornerShape(18.dp, 18.dp, 6.dp, 18.dp)
private val PillShape = RoundedCornerShape(50)

@Composable
fun ChatScreen(
    messages: List<ChatUiMessage>,
    proposals: List<ProposalDto>,
    busyProposalIds: Set<Long>,
    attachedPdfs: List<AttachedPdf>,
    isSending: Boolean,
    activeEngineLabel: String,
    onSendMessage: (String) -> Unit,
    onAcceptProposal: (ProposalDto) -> Unit,
    onCancelProposal: (ProposalDto) -> Unit,
    onPickPdf: () -> Unit,
    onRemovePdf: (Long) -> Unit,
    modifier: Modifier = Modifier,
) {
    var draft by rememberSaveable { mutableStateOf("") }
    var queueExpanded by rememberSaveable { mutableStateOf(false) }
    val listState = rememberLazyListState()

    LaunchedEffect(proposals.size) {
        if (proposals.isNotEmpty()) queueExpanded = true
    }

    LaunchedEffect(messages.size) {
        if (messages.isNotEmpty()) listState.animateScrollToItem(messages.lastIndex)
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .padding(vertical = 4.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        // 1) Compact top strip (logo lives solely in top-left TopBar)
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            EngineBadge(activeEngineLabel)
            Spacer(Modifier.weight(1f))
            ProposalQueueBanner(
                count = proposals.size,
                expanded = queueExpanded,
                onToggle = { queueExpanded = !queueExpanded }
            )
        }

        if (queueExpanded && proposals.isNotEmpty()) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 240.dp)
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                proposals.forEach { proposal ->
                    ProposalCard(
                        proposal = proposal,
                        isBusy = busyProposalIds.contains(proposal.proposalId),
                        onAccept = { onAcceptProposal(proposal) },
                        onCancel = { onCancelProposal(proposal) }
                    )
                }
            }
        }

        // 2) Frosted chat history frame
        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .clip(RoundedCornerShape(20.dp))
                .background(KumoGlassSubtle)
                .border(1.dp, KumoGlassBorder, RoundedCornerShape(20.dp))
                .padding(14.dp)
        ) {
            if (messages.isEmpty()) {
                Column(
                    modifier = Modifier.fillMaxSize(),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.Center
                ) {
                    KumoLogo(size = 72.dp)
                    Spacer(Modifier.height(14.dp))
                    Text(
                        text = "Ask Kumo about tasks, events, or PDFs",
                        color = KumoInk.copy(alpha = 0.68f),
                        style = MaterialTheme.typography.bodyMedium
                    )
                }
            } else {
                LazyColumn(
                    state = listState,
                    modifier = Modifier.fillMaxSize(),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                    contentPadding = PaddingValues(vertical = 2.dp)
                ) {
                    items(messages) { message ->
                        MessageBubble(message)
                    }
                }
            }
        }

        // 3) Removable PDF chips
        if (attachedPdfs.isNotEmpty()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                attachedPdfs.forEach { pdf ->
                    PdfChip(pdf = pdf, onRemove = { onRemovePdf(pdf.id) })
                }
            }
        }

        // 4) Frosted bottom input box
        val canSend = draft.isNotBlank() && !isSending
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(20.dp))
                .background(KumoGlassCard)
                .border(1.5.dp, KumoGlassBorder, RoundedCornerShape(20.dp))
                .padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            BasicTextField(
                value = draft,
                onValueChange = { draft = it },
                modifier = Modifier.fillMaxWidth(),
                textStyle = TextStyle(
                    color = KumoInk,
                    fontSize = 15.sp,
                    lineHeight = 21.sp
                ),
                cursorBrush = SolidColor(KumoDeep),
                maxLines = 4,
                decorationBox = { inner ->
                    Box {
                        if (draft.isEmpty()) {
                            Text(
                                text = "Message Kumo…",
                                color = KumoInk.copy(alpha = 0.45f),
                                fontSize = 15.sp,
                                lineHeight = 21.sp
                            )
                        }
                        inner()
                    }
                }
            )

            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Box(
                    modifier = Modifier
                        .clip(PillShape)
                        .background(KumoGlassInput)
                        .border(1.dp, KumoGlassBorder, PillShape)
                        .clickable(enabled = !isSending) { onPickPdf() }
                        .padding(horizontal = 14.dp, vertical = 8.dp)
                ) {
                    Text(
                        text = "+ PDF",
                        color = KumoInk,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Medium
                    )
                }

                Spacer(Modifier.weight(1f))

                Box(
                    modifier = Modifier
                        .clip(PillShape)
                        .background(
                            if (canSend) {
                                KumoSendButtonBrush
                            } else {
                                Brush.linearGradient(
                                    listOf(
                                        KumoGlassSubtle,
                                        KumoGlassSubtle
                                    )
                                )
                            }
                        )
                        .then(
                            if (canSend) {
                                Modifier.clickable {
                                    onSendMessage(draft.trim())
                                    draft = ""
                                }
                            } else {
                                Modifier
                            }
                        )
                        .padding(horizontal = 22.dp, vertical = 9.dp)
                ) {
                    Text(
                        text = if (isSending) "Sending…" else "Send",
                        color = if (canSend) KumoCloud else KumoInk.copy(alpha = 0.45f),
                        fontSize = 14.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                }
            }
        }
    }
}

@Composable
private fun EngineBadge(label: String) {
    Box(
        modifier = Modifier
            .clip(PillShape)
            .background(KumoGlassInput)
            .border(1.dp, KumoGlassBorder, PillShape)
            .padding(horizontal = 12.dp, vertical = 6.dp)
    ) {
        Text(
            text = label,
            color = KumoDeep,
            fontSize = 12.sp,
            fontWeight = FontWeight.SemiBold
        )
    }
}

@Composable
private fun MessageBubble(message: ChatUiMessage) {
    val isUser = message.isUser
    val shape = if (isUser) BubbleShapeUser else BubbleShapeKumo
    val rowModifier = if (isUser) {
        Modifier.fillMaxWidth()
    } else {
        Modifier.fillMaxWidth()
    }

    Row(
        modifier = rowModifier,
        horizontalArrangement = if (isUser) Arrangement.End else Arrangement.Start
    ) {
        Column(
            modifier = Modifier.widthIn(max = 300.dp),
            horizontalAlignment = if (isUser) Alignment.End else Alignment.Start,
            verticalArrangement = Arrangement.spacedBy(4.dp)
        ) {
            Box(
                modifier = Modifier
                    .clip(shape)
                    .background(if (isUser) Color.White.copy(alpha = 0.86f) else KumoDeep.copy(alpha = 0.90f))
                    .border(
                        1.5.dp,
                        if (isUser) KumoGlassBorder else Color.White.copy(alpha = 0.55f),
                        shape
                    )
                    .padding(horizontal = 14.dp, vertical = 10.dp)
            ) {
                Text(
                    text = message.text,
                    color = if (isUser) KumoBlack else KumoCloud,
                    style = MaterialTheme.typography.bodyMedium
                )
            }
            message.meta
                .takeIf { it.isNotBlank() }
                ?.let { meta ->
                    Text(
                        text = meta,
                        color = KumoInk.copy(alpha = 0.72f),
                        fontSize = 11.sp
                    )
                }
        }
    }
}

@Composable
private fun PdfChip(pdf: AttachedPdf, onRemove: () -> Unit) {
    Row(
        modifier = Modifier
            .clip(PillShape)
            .background(KumoGlassInput)
            .border(1.dp, KumoGlassBorder, PillShape)
            .padding(start = 12.dp, end = 6.dp, top = 5.dp, bottom = 5.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        Text(
            text = pdf.fileName,
            color = KumoInk,
            fontSize = 12.sp,
            fontWeight = FontWeight.Medium
        )
        Box(
            modifier = Modifier
                .clip(PillShape)
                .background(KumoSky.copy(alpha = 0.22f))
                .clickable(onClick = onRemove)
                .padding(horizontal = 8.dp, vertical = 2.dp)
        ) {
            Text(
                text = "×",
                color = KumoDeep,
                fontSize = 13.sp,
                fontWeight = FontWeight.Bold
            )
        }
    }
}
