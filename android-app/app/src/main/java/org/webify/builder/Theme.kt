package org.webify.builder

import android.provider.Settings
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/**
 * Тема Webify в духе Material 3 Expressive.
 *
 * Material 3 в Compose BOM 2024.12.01 (material3 1.3.x) ещё не содержит
 * Expressive-компонентов (MaterialExpressiveTheme, MotionScheme), поэтому
 * фирменные токены и поведение (shape morph, пружины, wavy progress)
 * заданы здесь и в Ui.kt напрямую: палитра из seed #006A60, один герой
 * на экран, тональные группы без разделителей, уважение к reduced motion.
 */

// Фирменные цвета знака Webify (совпадают с assets/webify-icon.svg).
val BrandDeep: Color = Color(0xFF00382F)
val BrandTeal: Color = Color(0xFF006A60)
val BrandBright: Color = Color(0xFF26A69A)
val BrandSpark: Color = Color(0xFFE8F5A2)

const val BRAND_THEME_COLOR: String = "#006A60"
const val BRAND_BACKGROUND_COLOR: String = "#F4FBF7"

@Immutable
data class WColors(
    val surface: Color,
    val onSurface: Color,
    val onSurfaceVariant: Color,
    val surfaceContainerLowest: Color,
    val surfaceContainerLow: Color,
    val surfaceContainer: Color,
    val surfaceContainerHigh: Color,
    val surfaceContainerHighest: Color,
    val primary: Color,
    val onPrimary: Color,
    val primaryContainer: Color,
    val onPrimaryContainer: Color,
    val secondary: Color,
    val onSecondary: Color,
    val secondaryContainer: Color,
    val onSecondaryContainer: Color,
    val outline: Color,
    val outlineVariant: Color,
    val highlight: Color,
    val onHighlight: Color,
    val positive: Color,
    val error: Color,
    val onError: Color,
    val errorContainer: Color,
    val onErrorContainer: Color,
    val scrim: Color,
)

val LightWColors = WColors(
    surface = Color(0xFFF4FBF7),
    onSurface = Color(0xFF0F2A26),
    onSurfaceVariant = Color(0xFF4B6B65),
    surfaceContainerLowest = Color(0xFFFFFFFF),
    surfaceContainerLow = Color(0xFFEAF5F0),
    surfaceContainer = Color(0xFFDFF0EA),
    surfaceContainerHigh = Color(0xFFD3EAE3),
    surfaceContainerHighest = Color(0xFFC7E3DB),
    primary = Color(0xFF006A60),
    onPrimary = Color(0xFFFFFFFF),
    primaryContainer = Color(0xFFB4F0E5),
    onPrimaryContainer = Color(0xFF00201C),
    secondary = Color(0xFF46625B),
    onSecondary = Color(0xFFFFFFFF),
    secondaryContainer = Color(0xFFCDE8E1),
    onSecondaryContainer = Color(0xFF06201B),
    outline = Color(0xFF6E8A83),
    outlineVariant = Color(0xFFB7D2CA),
    highlight = Color(0xFFE8F5A2),
    onHighlight = Color(0xFF243100),
    positive = Color(0xFF1B6D3B),
    error = Color(0xFFA8362A),
    onError = Color(0xFFFFFFFF),
    errorContainer = Color(0xFFFFDAD4),
    onErrorContainer = Color(0xFF3D0600),
    scrim = Color(0x99000000),
)

val DarkWColors = WColors(
    surface = Color(0xFF0B1F1B),
    onSurface = Color(0xFFD4EBE4),
    onSurfaceVariant = Color(0xFFA6C4BC),
    surfaceContainerLowest = Color(0xFF06120F),
    surfaceContainerLow = Color(0xFF112723),
    surfaceContainer = Color(0xFF162E29),
    surfaceContainerHigh = Color(0xFF1D3A34),
    surfaceContainerHighest = Color(0xFF264740),
    primary = Color(0xFF7BE2D2),
    onPrimary = Color(0xFF003730),
    primaryContainer = Color(0xFF005048),
    onPrimaryContainer = Color(0xFFB4F0E5),
    secondary = Color(0xFFB1CCC5),
    onSecondary = Color(0xFF1E352F),
    secondaryContainer = Color(0xFF2E4A44),
    onSecondaryContainer = Color(0xFFCDE8E1),
    outline = Color(0xFF7E9C94),
    outlineVariant = Color(0xFF3A5851),
    highlight = Color(0xFFE8F5A2),
    onHighlight = Color(0xFF243100),
    positive = Color(0xFF7FD9A3),
    error = Color(0xFFFFB4AB),
    onError = Color(0xFF690005),
    errorContainer = Color(0xFF7E1B12),
    onErrorContainer = Color(0xFFFFDAD4),
    scrim = Color(0xCC000000),
)

private fun WColors.toColorScheme(dark: Boolean): ColorScheme {
    val base = if (dark) darkColorScheme() else lightColorScheme()
    return base.copy(
        primary = primary,
        onPrimary = onPrimary,
        primaryContainer = primaryContainer,
        onPrimaryContainer = onPrimaryContainer,
        secondary = secondary,
        onSecondary = onSecondary,
        secondaryContainer = secondaryContainer,
        onSecondaryContainer = onSecondaryContainer,
        tertiary = secondary,
        onTertiary = onSecondary,
        tertiaryContainer = secondaryContainer,
        onTertiaryContainer = onSecondaryContainer,
        background = surface,
        onBackground = onSurface,
        surface = surface,
        onSurface = onSurface,
        surfaceVariant = surfaceContainerHighest,
        onSurfaceVariant = onSurfaceVariant,
        surfaceContainerLowest = surfaceContainerLowest,
        surfaceContainerLow = surfaceContainerLow,
        surfaceContainer = surfaceContainer,
        surfaceContainerHigh = surfaceContainerHigh,
        surfaceContainerHighest = surfaceContainerHighest,
        outline = outline,
        outlineVariant = outlineVariant,
        error = error,
        onError = onError,
        errorContainer = errorContainer,
        onErrorContainer = onErrorContainer,
        scrim = scrim,
    )
}

private val AppTypography = Typography(
    displayLarge = TextStyle(
        fontFamily = FontFamily.Serif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 57.sp,
        lineHeight = 64.sp,
        letterSpacing = (-0.5).sp,
    ),
    displayMedium = TextStyle(
        fontFamily = FontFamily.Serif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 45.sp,
        lineHeight = 52.sp,
        letterSpacing = (-0.25).sp,
    ),
    displaySmall = TextStyle(
        fontFamily = FontFamily.Serif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 36.sp,
        lineHeight = 44.sp,
    ),
    headlineMedium = TextStyle(
        fontFamily = FontFamily.Serif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 28.sp,
        lineHeight = 36.sp,
    ),
    headlineSmall = TextStyle(
        fontFamily = FontFamily.Serif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 24.sp,
        lineHeight = 32.sp,
    ),
    titleLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 22.sp,
        lineHeight = 28.sp,
    ),
    titleMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 16.sp,
        lineHeight = 24.sp,
        letterSpacing = 0.1.sp,
    ),
    titleSmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 14.sp,
        lineHeight = 20.sp,
        letterSpacing = 0.1.sp,
    ),
    bodyLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 16.sp,
        lineHeight = 24.sp,
    ),
    bodyMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 14.sp,
        lineHeight = 20.sp,
        letterSpacing = 0.25.sp,
    ),
    bodySmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 12.sp,
        lineHeight = 16.sp,
        letterSpacing = 0.4.sp,
    ),
    labelLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 14.sp,
        lineHeight = 20.sp,
        letterSpacing = 0.1.sp,
    ),
    labelMedium = TextStyle(
        fontFamily = FontFamily.Monospace,
        fontWeight = FontWeight.Medium,
        fontSize = 12.sp,
        lineHeight = 16.sp,
        letterSpacing = 0.6.sp,
    ),
    labelSmall = TextStyle(
        fontFamily = FontFamily.Monospace,
        fontWeight = FontWeight.Medium,
        fontSize = 11.sp,
        lineHeight = 14.sp,
        letterSpacing = 0.4.sp,
    ),
)

private val AppShapes = Shapes(
    extraSmall = RoundedCornerShape(4.dp),
    small = RoundedCornerShape(8.dp),
    medium = RoundedCornerShape(12.dp),
    large = RoundedCornerShape(16.dp),
    extraLarge = RoundedCornerShape(28.dp),
)

val LocalWColors = staticCompositionLocalOf { LightWColors }
val LocalReducedMotion = staticCompositionLocalOf { false }

object WTheme {
    val colors: WColors
        @Composable
        @ReadOnlyComposable
        get() = LocalWColors.current

    val reducedMotion: Boolean
        @Composable
        @ReadOnlyComposable
        get() = LocalReducedMotion.current
}

/** Система просит убрать анимации (Настройки → Специальные возможности). */
@Composable
fun rememberReducedMotion(): Boolean {
    val context = LocalContext.current
    return remember(context) {
        runCatching {
            Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f
        }.getOrDefault(false)
    }
}

@Composable
fun WebifyTheme(content: @Composable () -> Unit) {
    val themeId = AppThemeRuntime.selectedId
    val theme = AppThemeStore.findById(themeId) ?: AppThemeStore.defaultTheme
    val dark = isSystemInDarkTheme()
    val palette = theme.palette(dark)
    val scheme = remember(theme.id, dark) { palette.toColorScheme(dark) }
    val reducedMotion = rememberReducedMotion()

    CompositionLocalProvider(
        LocalWColors provides palette,
        LocalReducedMotion provides reducedMotion,
    ) {
        MaterialTheme(
            colorScheme = scheme,
            typography = AppTypography,
            shapes = AppShapes,
            content = content,
        )
    }
}
