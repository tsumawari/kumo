package dev.kumo.mobile.ui.components

import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.kumo.mobile.R
import dev.kumo.mobile.core.AppPage
import dev.kumo.mobile.ui.theme.KumoCloud
import dev.kumo.mobile.ui.theme.KumoDanger
import dev.kumo.mobile.ui.theme.KumoDeep
import dev.kumo.mobile.ui.theme.KumoGlassBorder
import dev.kumo.mobile.ui.theme.KumoGlassCard
import dev.kumo.mobile.ui.theme.KumoInk
import dev.kumo.mobile.ui.theme.KumoMint

private val PillShape = RoundedCornerShape(999.dp)
private val DividerColor = Color.White.copy(alpha = 0.45f)

// ---------------------------------------------------------------------------
// Segmented pill toggle — Chat | Schedule
// ---------------------------------------------------------------------------

@Composable
fun <T> SegmentedToggle(
    options: List<Pair<T, String>>,
    selected: T,
    onSelect: (T) -> Unit,
    modifier: Modifier = Modifier,
    fillWidth: Boolean = false,
) {
    Row(
        modifier = modifier
            .background(Color.White.copy(alpha = 0.34f), PillShape)
            .border(1.5.dp, KumoGlassBorder, PillShape)
            .padding(3.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        options.forEachIndexed { index, (value, label) ->
            if (index > 0) {
                Box(
                    modifier = Modifier
                        .width(1.dp)
                        .height(22.dp)
                        .background(KumoDeep.copy(alpha = 0.22f))
                )
            }

            val isActive = value == selected
            val shape = when {
                options.size == 1 -> PillShape
                index == 0 -> RoundedCornerShape(topStart = 999.dp, bottomStart = 999.dp)
                index == options.lastIndex -> RoundedCornerShape(topEnd = 999.dp, bottomEnd = 999.dp)
                else -> RoundedCornerShape(0.dp)
            }

            val itemMod = if (fillWidth) Modifier.weight(1f) else Modifier
            Box(
                modifier = itemMod
                    .clip(shape)
                    .background(if (isActive) KumoCloud else Color.Transparent)
                    .clickable { onSelect(value) }
                    .padding(horizontal = if (fillWidth) 8.dp else 14.dp, vertical = 8.dp),
                contentAlignment = Alignment.Center
            ) {
                Text(
                    text = label,
                    style = MaterialTheme.typography.labelMedium,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    color = if (isActive) KumoDeep else KumoInk
                )
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Frosted glass surface
// ---------------------------------------------------------------------------

@Composable
fun GlassCard(
    modifier: Modifier = Modifier,
    cornerRadius: Dp = 20.dp,
    contentPadding: PaddingValues = PaddingValues(14.dp),
    content: @Composable ColumnScope.() -> Unit
) {
    val shape = RoundedCornerShape(cornerRadius)
    Column(
        modifier = modifier
            .background(KumoGlassCard, shape)
            .border(1.5.dp, KumoGlassBorder, shape)
            .padding(contentPadding),
        content = content
    )
}

// ---------------------------------------------------------------------------
// Pixel-art cloud logo
// ---------------------------------------------------------------------------

@Composable
fun KumoLogo(size: Dp = 44.dp, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val logo = remember(context) {
        BitmapFactory.decodeResource(context.resources, R.drawable.kumo_logo)?.asImageBitmap()
    } ?: return

    Image(
        bitmap = logo,
        contentDescription = "Kumo",
        modifier = modifier.size(size),
        filterQuality = FilterQuality.None
    )
}

// ---------------------------------------------------------------------------
// Top bar
// ---------------------------------------------------------------------------

@Composable
fun KumoTopBar(
    activePage: AppPage,
    isConnected: Boolean,
    onSelectPage: (AppPage) -> Unit,
    modifier: Modifier = Modifier
) {
    val settingsOpen = activePage == AppPage.SETTINGS

    Row(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 4.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            KumoLogo(size = 34.dp)
            Spacer(Modifier.width(10.dp))
            SegmentedToggle(
                options = listOf(AppPage.CHAT to "Chat", AppPage.SCHEDULE to "Schedule"),
                selected = activePage,
                onSelect = onSelectPage
            )
        }

        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(
                modifier = Modifier
                    .size(9.dp)
                    .background(
                        color = if (isConnected) KumoMint else KumoDanger,
                        shape = PillShape
                    )
                    .border(1.dp, Color.White.copy(alpha = 0.65f), PillShape)
            )
            Spacer(Modifier.width(10.dp))
            SettingsToggleButton(
                checked = settingsOpen,
                onToggle = {
                    onSelectPage(if (settingsOpen) AppPage.CHAT else AppPage.SETTINGS)
                }
            )
        }
    }
}

@Composable
private fun SettingsToggleButton(checked: Boolean, onToggle: () -> Unit) {
    val shape = RoundedCornerShape(12.dp)
    Box(
        modifier = Modifier
            .size(38.dp)
            .clip(shape)
            .background(if (checked) KumoDeep else Color.White.copy(alpha = 0.42f))
            .border(1.5.dp, if (checked) KumoDeep else KumoGlassBorder, shape)
            .clickable(onClick = onToggle),
        contentAlignment = Alignment.Center
    ) {
        Icon(
            imageVector = Icons.Rounded.Settings,
            contentDescription = "Settings",
            tint = if (checked) KumoCloud else KumoInk,
            modifier = Modifier.size(20.dp)
        )
    }
}
