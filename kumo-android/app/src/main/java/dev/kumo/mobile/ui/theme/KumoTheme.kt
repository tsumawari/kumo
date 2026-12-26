package dev.kumo.mobile.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp

// ---------------------------------------------------------------------------
// Kumo palette — mirrors waybar-front/style.css (sky-blue & cloud-white)
// ---------------------------------------------------------------------------

val KumoSkyTop = Color(0xFF97C9ED)
val KumoSkyMid = Color(0xFFA3CAEB)
val KumoSkyBot = Color(0xFFB5D7F2)

val KumoDeep = Color(0xFF2C82C4)
val KumoSky = Color(0xFF4AA3DD)

val KumoInk = Color(0xFF15304A)
val KumoCloud = Color(0xFFFFFFFF)
val KumoBlack = Color(0xFF111418)

val KumoMint = Color(0xFF39A98A)
val KumoDanger = Color(0xFFD63E3E)

// Frosted-glass surfaces
val KumoGlassCard = Color.White.copy(alpha = 0.24f)
val KumoGlassBorder = Color.White.copy(alpha = 0.72f)
val KumoGlassSubtle = Color.White.copy(alpha = 0.14f)
val KumoGlassInput = Color.White.copy(alpha = 0.78f)

// ---------------------------------------------------------------------------
// Gradients
// ---------------------------------------------------------------------------

val KumoBackgroundBrush: Brush = Brush.verticalGradient(
    colors = listOf(KumoSkyTop, KumoSkyMid, KumoSkyBot)
)

val KumoSendButtonBrush: Brush = Brush.verticalGradient(
    colors = listOf(KumoSky, KumoDeep)
)

// ---------------------------------------------------------------------------
// Material3 color scheme
// ---------------------------------------------------------------------------

val KumoColorScheme = lightColorScheme(
    primary = KumoDeep,
    onPrimary = KumoCloud,
    primaryContainer = KumoSky,
    onPrimaryContainer = KumoCloud,
    inversePrimary = KumoSky,

    secondary = KumoSky,
    onSecondary = KumoCloud,
    secondaryContainer = KumoGlassCard,
    onSecondaryContainer = KumoInk,

    tertiary = KumoMint,
    onTertiary = KumoCloud,
    tertiaryContainer = KumoGlassSubtle,
    onTertiaryContainer = KumoInk,

    background = KumoSkyBot,
    onBackground = KumoInk,
    surface = KumoCloud,
    onSurface = KumoInk,
    surfaceVariant = KumoGlassCard,
    onSurfaceVariant = KumoInk.copy(alpha = 0.72f),
    surfaceTint = KumoSky,
    surfaceDisabled = KumoGlassSubtle,
    onSurfaceDisabled = KumoInk.copy(alpha = 0.38f),

    inverseSurface = KumoBlack,
    inverseOnSurface = KumoCloud,

    error = KumoDanger,
    onError = KumoCloud,
    errorContainer = KumoDanger.copy(alpha = 0.18f),
    onErrorContainer = KumoDanger,

    outline = KumoGlassBorder,
    outlineVariant = KumoGlassSubtle,
    scrim = KumoBlack.copy(alpha = 0.42f)
)

private val KumoTypography = Typography(
    headlineSmall = TextStyle(
        fontFamily = FontFamily.Default,
        fontWeight = FontWeight.SemiBold,
        fontSize = 24.sp,
        lineHeight = 30.sp
    ),
    titleMedium = TextStyle(
        fontFamily = FontFamily.Default,
        fontWeight = FontWeight.SemiBold,
        fontSize = 17.sp,
        lineHeight = 23.sp
    ),
    bodyMedium = TextStyle(
        fontFamily = FontFamily.Default,
        fontWeight = FontWeight.Normal,
        fontSize = 15.sp,
        lineHeight = 21.sp
    ),
    labelMedium = TextStyle(
        fontFamily = FontFamily.Default,
        fontWeight = FontWeight.Medium,
        fontSize = 13.sp,
        lineHeight = 18.sp
    )
)

// ---------------------------------------------------------------------------
// Theme entry point
// ---------------------------------------------------------------------------

@Composable
fun KumoTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = KumoColorScheme,
        typography = KumoTypography,
        content = content
    )
}
