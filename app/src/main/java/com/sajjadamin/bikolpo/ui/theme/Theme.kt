package com.sajjadamin.bikolpo.ui.theme

import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext

@Immutable
data class KeyboardPalette(
    val isDark: Boolean,
    val backdrop: Color,
    val keySurface: Color,
    val keyBorder: Color,
    val functionKeySurface: Color,
    val canvasSurface: Color,
    val canvasBorder: Color,
    val textPrimary: Color,
    val textSecondary: Color,
    val textMuted: Color,
    val accent: Color,
    val onAccent: Color,
    val actionContainer: Color,
    val onActionContainer: Color,
    val recordingRed: Color,
    val onRecordingRed: Color,
    val readyGreen: Color,
    val warnAmber: Color
)

val LocalKeyboardPalette = staticCompositionLocalOf {
    buildKeyboardPalette(isDark = false, colorScheme = FallbackLightColorScheme)
}

private val FallbackLightColorScheme = lightColorScheme(
    primary = LightSystemBlue,
    onPrimary = Color.White,
    primaryContainer = LightSystemBlueContainer,
    onPrimaryContainer = LightOnBlueContainer,
    background = Color(0xFFF8F9FA),
    onBackground = LightTextPrimary,
    surface = Color.White,
    onSurface = LightTextPrimary,
    surfaceVariant = Color(0xFFF1F3F4),
    onSurfaceVariant = LightTextSecondary,
    outline = LightKeyBorder,
    outlineVariant = Color(0xFFE0E3E7),
    error = LightRecordingRed,
    onError = Color.White
)

private val FallbackDarkColorScheme = darkColorScheme(
    primary = DarkSystemBlue,
    onPrimary = Color(0xFF062E6F),
    primaryContainer = DarkSystemBlueContainer,
    onPrimaryContainer = DarkOnBlueContainer,
    background = DarkBackdrop,
    onBackground = DarkTextPrimary,
    surface = Color(0xFF232528),
    onSurface = DarkTextPrimary,
    surfaceVariant = Color(0xFF2B2D30),
    onSurfaceVariant = DarkTextSecondary,
    outline = DarkKeyBorder,
    outlineVariant = Color(0xFF33363A),
    error = DarkRecordingRed,
    onError = Color(0xFF601410)
)

private fun buildKeyboardPalette(
    isDark: Boolean,
    colorScheme: ColorScheme,
    wallpaperDerived: Boolean = false
): KeyboardPalette {
    if (wallpaperDerived) {
        // Monet: every keyboard surface is taken from the wallpaper-derived scheme so the
        // whole keyboard (backdrop, keys, function keys, canvas) follows the wallpaper.
        return KeyboardPalette(
            isDark = isDark,
            backdrop = colorScheme.surfaceContainer,
            keySurface = colorScheme.surfaceContainerLowest,
            keyBorder = colorScheme.outlineVariant,
            functionKeySurface = colorScheme.surfaceContainerHigh,
            canvasSurface = colorScheme.surfaceContainerLow,
            canvasBorder = colorScheme.outlineVariant,
            textPrimary = colorScheme.onSurface,
            textSecondary = colorScheme.onSurfaceVariant,
            textMuted = colorScheme.outline,
            accent = colorScheme.primary,
            onAccent = colorScheme.onPrimary,
            actionContainer = colorScheme.primaryContainer,
            onActionContainer = colorScheme.onPrimaryContainer,
            recordingRed = if (isDark) DarkRecordingRed else LightRecordingRed,
            onRecordingRed = if (isDark) Color(0xFF200807) else Color.White,
            readyGreen = if (isDark) DarkReadyGreen else LightReadyGreen,
            warnAmber = if (isDark) DarkWarnAmber else LightWarnAmber
        )
    }
    return if (isDark) {
        KeyboardPalette(
            isDark = true,
            backdrop = DarkBackdrop,
            keySurface = DarkKeySurface,
            keyBorder = DarkKeyBorder,
            functionKeySurface = DarkFunctionKey,
            canvasSurface = DarkCanvasSurface,
            canvasBorder = DarkKeyBorder,
            textPrimary = DarkTextPrimary,
            textSecondary = DarkTextSecondary,
            textMuted = DarkTextMuted,
            accent = colorScheme.primary,
            onAccent = colorScheme.onPrimary,
            actionContainer = colorScheme.primaryContainer,
            onActionContainer = colorScheme.onPrimaryContainer,
            recordingRed = DarkRecordingRed,
            onRecordingRed = Color(0xFF200807),
            readyGreen = DarkReadyGreen,
            warnAmber = DarkWarnAmber
        )
    } else {
        KeyboardPalette(
            isDark = false,
            backdrop = LightBackdrop,
            keySurface = LightKeySurface,
            keyBorder = LightKeyBorder,
            functionKeySurface = LightFunctionKey,
            canvasSurface = LightCanvasSurface,
            canvasBorder = LightKeyBorder,
            textPrimary = LightTextPrimary,
            textSecondary = LightTextSecondary,
            textMuted = LightTextMuted,
            accent = colorScheme.primary,
            onAccent = colorScheme.onPrimary,
            actionContainer = colorScheme.primaryContainer,
            onActionContainer = colorScheme.onPrimaryContainer,
            recordingRed = LightRecordingRed,
            onRecordingRed = Color.White,
            readyGreen = LightReadyGreen,
            warnAmber = LightWarnAmber
        )
    }
}

@Composable
fun BikolpoTheme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    content: @Composable () -> Unit
) {
    val context = LocalContext.current
    val wallpaperDerived = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
    val colorScheme = if (wallpaperDerived) {
        if (darkTheme) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
    } else {
        if (darkTheme) FallbackDarkColorScheme else FallbackLightColorScheme
    }

    val keyboardPalette = buildKeyboardPalette(
        isDark = darkTheme,
        colorScheme = colorScheme,
        wallpaperDerived = wallpaperDerived
    )

    CompositionLocalProvider(LocalKeyboardPalette provides keyboardPalette) {
        MaterialTheme(
            colorScheme = colorScheme,
            content = content
        )
    }
}
