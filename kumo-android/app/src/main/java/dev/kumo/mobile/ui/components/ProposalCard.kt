package dev.kumo.mobile.ui.components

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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.KeyboardArrowUp
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.kumo.mobile.core.ProposalDto
import dev.kumo.mobile.ui.theme.KumoBlack
import dev.kumo.mobile.ui.theme.KumoDanger
import dev.kumo.mobile.ui.theme.KumoDeep
import dev.kumo.mobile.ui.theme.KumoInk

private val CardShape = RoundedCornerShape(16.dp)
private val PillShape = RoundedCornerShape(50)

private fun ProposalDto.badgeLabel(): String = when (kind) {
    "task" -> "TASK"
    "event" -> "EVENT"
    "delete_event" -> "DELETE EVENT"
    else -> kind.uppercase()
}

private fun ProposalDto.badgeColors(): Pair<Color, Color> = when (kind) {
    "task" -> Color.White.copy(alpha = 0.85f) to KumoDeep
    "event" -> KumoDeep.copy(alpha = 0.85f) to Color.White
    "delete_event" -> KumoDanger.copy(alpha = 0.90f) to Color.White
    else -> Color.White.copy(alpha = 0.85f) to KumoDeep
}

private fun ProposalDto.displayTitle(): String =
    (task?.title ?: event?.title).orEmpty().ifBlank { "Untitled proposal" }

private fun ProposalDto.metadataLine(): String {
    val muted = mutableListOf<String>()
    val t = task
    val ev = event
    if (kind == "task" && t != null) {
        if (t.category.isNotBlank()) muted += t.category
        if (t.deadline.isNotBlank()) muted += t.deadline
        if (t.workTimeHours > 0.0) muted += String.format("%.1fh", t.workTimeHours)
        if (t.priority > 0) muted += "P${t.priority}"
        if (t.enjoyment > 0) muted += "E${t.enjoyment}"
    } else if (ev != null) {
        if (ev.category.isNotBlank()) muted += ev.category
        if (ev.start.isNotBlank() || ev.end.isNotBlank()) muted += "${ev.start}–${ev.end}"
        if (ev.priority > 0) muted += "P${ev.priority}"
    }
    return muted.joinToString(" · ")
}

@Composable
fun ProposalCard(
    proposal: ProposalDto,
    isBusy: Boolean,
    onAccept: () -> Unit,
    onCancel: () -> Unit,
    modifier: Modifier = Modifier
) {
    val (badgeBg, badgeFg) = proposal.badgeColors()
    val acceptLabel = if (proposal.kind == "delete_event") "Delete" else "Add"

    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(CardShape)
            .background(Color.White.copy(alpha = 0.20f))
            .border(1.5.dp, Color.White.copy(alpha = 0.68f), CardShape)
            .padding(14.dp)
    ) {
        Box(
            modifier = Modifier
                .clip(PillShape)
                .background(badgeBg)
                .padding(horizontal = 10.dp, vertical = 4.dp)
        ) {
            Text(
                text = proposal.badgeLabel(),
                color = badgeFg,
                fontSize = 11.sp,
                fontWeight = FontWeight.Bold,
                letterSpacing = 0.6.sp
            )
        }

        Spacer(Modifier.height(8.dp))

        Text(
            text = proposal.displayTitle(),
            color = KumoInk,
            fontSize = 15.sp,
            fontWeight = FontWeight.Bold,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis
        )

        val meta = proposal.metadataLine()
        if (meta.isNotBlank()) {
            Spacer(Modifier.height(3.dp))
            Text(
                text = meta,
                color = KumoInk.copy(alpha = 0.74f),
                fontSize = 12.sp,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis
            )
        }

        Spacer(Modifier.height(12.dp))

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            ProposalPillButton(
                label = acceptLabel,
                onClick = onAccept,
                enabled = !isBusy,
                solid = false,
                modifier = Modifier.weight(1f)
            )
            ProposalPillButton(
                label = "Cancel",
                onClick = onCancel,
                enabled = !isBusy,
                solid = true,
                modifier = Modifier.weight(1f)
            )
        }
    }
}

@Composable
private fun ProposalPillButton(
    label: String,
    onClick: () -> Unit,
    enabled: Boolean,
    solid: Boolean,
    modifier: Modifier = Modifier
) {
    val bg = when {
        solid -> KumoBlack
        label.equals("Delete", ignoreCase = true) -> KumoDanger
        else -> KumoDeep
    }
    val fg = if (enabled) Color.White else Color.White.copy(alpha = 0.65f)

    Box(
        modifier = modifier
            .height(38.dp)
            .clip(PillShape)
            .background(bg)
            .then(
                if (solid) Modifier else Modifier.border(
                    1.5.dp,
                    Color.White.copy(alpha = 0.72f),
                    PillShape
                )
            )
            .then(
                if (enabled) Modifier.clickable(onClick = onClick) else Modifier
            ),
        contentAlignment = Alignment.Center
    ) {
        if (enabled) {
            Text(
                text = label,
                color = fg,
                fontSize = 14.sp,
                fontWeight = FontWeight.Bold
            )
        } else {
            CircularProgressIndicator(
                modifier = Modifier.size(16.dp),
                color = Color.White,
                strokeWidth = 2.dp
            )
        }
    }
}

@Composable
fun ProposalQueueBanner(
    count: Int,
    expanded: Boolean,
    onToggle: () -> Unit,
    modifier: Modifier = Modifier
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(PillShape)
            .background(Color.White.copy(alpha = 0.24f))
            .border(1.5.dp, Color.White.copy(alpha = 0.72f), PillShape)
            .clickable(onClick = onToggle)
            .padding(horizontal = 14.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(
            text = "Pending Queue",
            color = KumoInk,
            fontSize = 13.sp,
            fontWeight = FontWeight.SemiBold
        )
        Spacer(Modifier.width(8.dp))
        Box(
            modifier = Modifier
                .clip(CircleShape)
                .background(Color.White.copy(alpha = 0.85f))
                .padding(horizontal = 8.dp, vertical = 2.dp),
            contentAlignment = Alignment.Center
        ) {
            Text(
                text = count.toString(),
                color = KumoDeep,
                fontSize = 12.sp,
                fontWeight = FontWeight.Bold
            )
        }
        Spacer(Modifier.weight(1f))
        Icon(
            imageVector = if (expanded) Icons.Rounded.KeyboardArrowUp else Icons.Rounded.KeyboardArrowDown,
            contentDescription = if (expanded) "Collapse queue" else "Expand queue",
            tint = KumoInk.copy(alpha = 0.74f)
        )
    }
}

@Composable
fun ProposalQueueColumn(
    proposals: List<ProposalDto>,
    busyIds: Set<Long>,
    onAccept: (ProposalDto) -> Unit,
    onCancel: (ProposalDto) -> Unit,
    modifier: Modifier = Modifier
) {
    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        proposals.forEach { proposal ->
            ProposalCard(
                proposal = proposal,
                isBusy = busyIds.contains(proposal.proposalId),
                onAccept = { onAccept(proposal) },
                onCancel = { onCancel(proposal) }
            )
        }
    }
}

@Composable
fun ProposalQueueSheet(
    proposals: List<ProposalDto>,
    expanded: Boolean,
    busyIds: Set<Long>,
    onToggle: () -> Unit,
    onAccept: (ProposalDto) -> Unit,
    onCancel: (ProposalDto) -> Unit,
    modifier: Modifier = Modifier
) {
    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        ProposalQueueBanner(
            count = proposals.size,
            expanded = expanded,
            onToggle = onToggle
        )
        if (expanded && proposals.isNotEmpty()) {
            ProposalQueueColumn(
                proposals = proposals,
                busyIds = busyIds,
                onAccept = onAccept,
                onCancel = onCancel
            )
        }
    }
}
