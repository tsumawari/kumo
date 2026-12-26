package dev.kumo.mobile.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.kumo.mobile.core.CalendarSpec
import dev.kumo.mobile.core.ScheduleView
import dev.kumo.mobile.ui.components.CalendarGrid
import dev.kumo.mobile.ui.components.SegmentedToggle
import dev.kumo.mobile.ui.theme.KumoCloud
import dev.kumo.mobile.ui.theme.KumoInk

@Composable
fun ScheduleScreen(
    spec: CalendarSpec,
    selectedView: ScheduleView,
    onSelectView: (ScheduleView) -> Unit,
    onPrevPeriod: () -> Unit,
    onNextPeriod: () -> Unit,
    onToday: () -> Unit,
    onRefresh: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier.fillMaxSize(),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Box(
            modifier = Modifier.fillMaxWidth(),
            contentAlignment = Alignment.Center,
        ) {
            SegmentedToggle(
                options = listOf(
                    ScheduleView.DAILY to "Daily",
                    ScheduleView.WEEKLY to "Weekly",
                    ScheduleView.MONTHLY to "Monthly",
                ),
                selected = selectedView,
                onSelect = onSelectView,
            )
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 2.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                NavPillButton(label = "‹", onClick = onPrevPeriod)
                Text(
                    text = spec.periodLabel.ifBlank { "Schedule" },
                    color = KumoInk,
                    fontSize = 13.5.sp,
                    fontWeight = FontWeight.Bold,
                    textAlign = TextAlign.Center,
                    modifier = Modifier.padding(horizontal = 4.dp),
                )
                NavPillButton(label = "›", onClick = onNextPeriod)
            }

            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                NavPillButton(label = "Today", onClick = onToday)
                Box(
                    modifier = Modifier
                        .size(32.dp)
                        .clip(RoundedCornerShape(999.dp))
                        .background(KumoCloud.copy(alpha = 0.26f))
                        .border(1.dp, KumoCloud.copy(alpha = 0.72f), RoundedCornerShape(999.dp))
                        .clickable(onClick = onRefresh),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Refresh,
                        contentDescription = "Refresh schedule",
                        tint = KumoInk,
                        modifier = Modifier.size(16.dp),
                    )
                }
            }
        }

        CalendarGrid(
            spec = spec,
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f),
        )
    }
}

@Composable
private fun NavPillButton(
    label: String,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .height(30.dp)
            .clip(RoundedCornerShape(999.dp))
            .background(KumoCloud.copy(alpha = 0.26f))
            .border(1.dp, KumoCloud.copy(alpha = 0.72f), RoundedCornerShape(999.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            color = KumoInk,
            fontSize = 13.sp,
            fontWeight = FontWeight.Bold,
        )
    }
}
