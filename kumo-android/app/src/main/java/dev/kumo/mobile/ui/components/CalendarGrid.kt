package dev.kumo.mobile.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.kumo.mobile.core.CalendarBlock
import dev.kumo.mobile.core.CalendarColumn
import dev.kumo.mobile.core.CalendarSpec
import dev.kumo.mobile.core.DeadlineMarker
import dev.kumo.mobile.core.EventTone
import dev.kumo.mobile.core.ScheduleView
import dev.kumo.mobile.ui.theme.KumoCloud
import dev.kumo.mobile.ui.theme.KumoDanger
import dev.kumo.mobile.ui.theme.KumoDeep
import dev.kumo.mobile.ui.theme.KumoGlassBorder
import dev.kumo.mobile.ui.theme.KumoInk
import dev.kumo.mobile.ui.theme.KumoMint
import dev.kumo.mobile.ui.theme.KumoSky

private val GutterWidth = 46.dp

@Composable
fun CalendarGrid(spec: CalendarSpec, modifier: Modifier = Modifier) {
    val horizontalScrollState = rememberScrollState()
    val verticalScrollState = rememberScrollState()
    val density = LocalDensity.current

    val rowHeight = spec.rowHeight.dp
    val rowHeightPx = with(density) { rowHeight.toPx() }
    val columnWidth = when (spec.view) {
        ScheduleView.DAILY -> 104.dp
        ScheduleView.WEEKLY -> 118.dp
        ScheduleView.MONTHLY -> 92.dp
    }

    LaunchedEffect(spec.view) {
        verticalScrollState.scrollTo(
            (spec.initialScrollUnit * rowHeightPx).toInt().coerceAtLeast(0)
        )
    }

    Column(modifier.fillMaxWidth()) {
        Row(Modifier.fillMaxWidth().horizontalScroll(horizontalScrollState)) {
            Spacer(Modifier.width(GutterWidth))
            spec.columns.forEach { column ->
                ColumnHeaderPill(column = column, width = columnWidth)
            }
        }

        Spacer(Modifier.height(8.dp))

        Row(
            Modifier
                .fillMaxWidth()
                .verticalScroll(verticalScrollState)
        ) {
            UnitGutter(spec = spec, rowHeight = rowHeight)
            Box(Modifier.weight(1f).horizontalScroll(horizontalScrollState)) {
                Row {
                    spec.columns.forEach { column ->
                        ColumnTimeline(
                            column = column,
                            spec = spec,
                            width = columnWidth,
                            rowHeight = rowHeight
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun ColumnHeaderPill(column: CalendarColumn, width: Dp) {
    val shape = RoundedCornerShape(12.dp)
    val background = if (column.isCurrent) KumoCloud else KumoCloud.copy(alpha = 0.20f)
    val titleColor = if (column.isCurrent) KumoDeep else KumoInk
    val subtitleColor = if (column.isCurrent) {
        KumoDeep.copy(alpha = 0.70f)
    } else {
        KumoInk.copy(alpha = 0.60f)
    }

    Box(
        Modifier
            .padding(horizontal = 3.dp, vertical = 2.dp)
            .width(width)
            .clip(shape)
            .background(background)
            .then(
                if (column.isCurrent) Modifier
                else Modifier.border(1.dp, KumoGlassBorder, shape)
            )
            .padding(horizontal = 8.dp, vertical = 6.dp)
    ) {
        Text(
            text = column.title,
            color = titleColor,
            fontSize = 12.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
        Text(
            text = column.subtitle,
            color = subtitleColor,
            fontSize = 9.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
    }
}

@Composable
private fun UnitGutter(spec: CalendarSpec, rowHeight: Dp) {
    Column(Modifier.width(GutterWidth)) {
        spec.unitLabels.forEach { label ->
            Box(
                Modifier
                    .fillMaxWidth()
                    .height(rowHeight)
                    .padding(end = 6.dp),
                contentAlignment = Alignment.CenterEnd
            ) {
                Text(
                    text = label,
                    color = KumoInk.copy(alpha = 0.55f),
                    fontSize = 10.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }
    }
}

@Composable
private fun ColumnTimeline(
    column: CalendarColumn,
    spec: CalendarSpec,
    width: Dp,
    rowHeight: Dp
) {
    Box(
        Modifier
            .width(width)
            .height(rowHeight * spec.unitsPerColumn)
            .padding(horizontal = 4.dp)
    ) {
        UnitDividers(units = spec.unitsPerColumn, rowHeight = rowHeight)
        column.blocks.forEach { block ->
            EventBlockView(block = block, rowHeight = rowHeight)
        }
        column.deadlines.forEach { deadline ->
            DeadlineMarkerView(deadline = deadline, rowHeight = rowHeight)
        }
        column.nowMarker?.let { marker ->
            NowMarkerView(unitPos = marker, rowHeight = rowHeight)
        }
    }
}

@Composable
private fun UnitDividers(units: Int, rowHeight: Dp) {
    Canvas(Modifier.fillMaxSize()) {
        val step = rowHeight.toPx()
        val stroke = 1.dp.toPx()
        for (index in 1 until units) {
            val y = index * step
            drawLine(
                color = KumoInk.copy(alpha = 0.08f),
                start = Offset(0f, y),
                end = Offset(size.width, y),
                strokeWidth = stroke
            )
        }
    }
}

@Composable
private fun EventBlockView(block: CalendarBlock, rowHeight: Dp) {
    val height = ((block.end - block.start).coerceAtLeast(0.45) * rowHeight.value).dp
    Box(
        Modifier
            .fillMaxWidth()
            .offset(y = (block.start * rowHeight.value).dp)
            .padding(horizontal = 2.dp, vertical = 1.dp)
            .height(height)
            .clip(RoundedCornerShape(10.dp))
            .background(block.tone.tint())
            .padding(horizontal = 6.dp, vertical = 4.dp)
    ) {
        Column {
            Text(
                text = block.title,
                color = Color.White,
                fontSize = 11.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            if (block.subtitle.isNotBlank()) {
                Text(
                    text = block.subtitle,
                    color = Color.White.copy(alpha = 0.85f),
                    fontSize = 9.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }
    }
}

@Composable
private fun DeadlineMarkerView(deadline: DeadlineMarker, rowHeight: Dp) {
    Box(
        Modifier
            .fillMaxWidth()
            .offset(y = (deadline.unitPos * rowHeight.value).dp)
    ) {
        Box(
            Modifier
                .fillMaxWidth()
                .height(2.dp)
                .background(KumoDanger)
        )
        Box(
            Modifier
                .offset(y = 3.dp)
                .clip(RoundedCornerShape(6.dp))
                .background(KumoDanger.copy(alpha = 0.14f))
                .padding(horizontal = 4.dp, vertical = 1.dp)
        ) {
            Text(
                text = "${deadline.title} · P${deadline.priority}",
                color = KumoDanger,
                fontSize = 8.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

@Composable
private fun NowMarkerView(unitPos: Double, rowHeight: Dp) {
    Box(
        Modifier
            .fillMaxWidth()
            .offset(y = (unitPos * rowHeight.value).dp)
    ) {
        Box(
            Modifier
                .fillMaxWidth()
                .height(2.dp)
                .background(KumoDeep)
        )
        Box(
            Modifier
                .offset(x = (-3).dp, y = (-2).dp)
                .size(6.dp)
                .clip(CircleShape)
                .background(KumoDeep)
        )
    }
}

private fun EventTone.tint(): Color = when (this) {
    EventTone.DEEP -> KumoDeep
    EventTone.SKY -> KumoSky
    EventTone.MINT -> KumoMint
}
