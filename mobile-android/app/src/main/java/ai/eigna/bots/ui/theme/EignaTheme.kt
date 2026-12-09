package ai.eigna.bots.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import ai.eigna.bots.core.BrandThemePalette

data class EignaExtendedColors(
    val canvas: Color,
    val surface1: Color,
    val surface2: Color,
    val surface3: Color,
    val ink: Color,
    val soft: Color,
    val muted: Color,
    val hairline: Color,
    val hairlineStrong: Color,
    val accent: Color,
    val accentInk: Color,
    val infoBg: Color,
    val infoInk: Color,
    val okBg: Color,
    val okInk: Color,
    val warnBg: Color,
    val warnInk: Color,
    val dangerBg: Color,
    val dangerInk: Color,
)

private val DarkExtended = EignaExtendedColors(
    canvas = Color(0xFF0B0C0E),
    surface1 = Color(0xFF14161A),
    surface2 = Color(0xFF1B1D21),
    surface3 = Color(0xFF23262B),
    ink = Color(0xFFFFFFFF),
    soft = Color(0xFFD5D8DC),
    muted = Color(0xFF8E939C),
    hairline = Color(0x1FFFFFFF),
    hairlineStrong = Color(0x33FFFFFF),
    accent = Color(0xFFFFFFFF),
    accentInk = Color(0xFF0B0C0E),
    infoBg = Color(0xFF1C232A),
    infoInk = Color(0xFF9DB6CC),
    okBg = Color(0xFF1B2421),
    okInk = Color(0xFF93ADA4),
    warnBg = Color(0xFF24201B),
    warnInk = Color(0xFFB9A68C),
    dangerBg = Color(0xFF271D1B),
    dangerInk = Color(0xFFC08E85),
)

private val LightExtended = EignaExtendedColors(
    canvas = Color(0xFFF7F8FA),
    surface1 = Color(0xFFFFFFFF),
    surface2 = Color(0xFFF2F3F5),
    surface3 = Color(0xFFE8EAEE),
    ink = Color(0xFF0D0E10),
    soft = Color(0xFF3A3E45),
    muted = Color(0xFF6B7079),
    hairline = Color(0x1F0D0E10),
    hairlineStrong = Color(0x380D0E10),
    accent = Color(0xFF0D0E10),
    accentInk = Color(0xFFFFFFFF),
    infoBg = Color(0xFFEAF1F7),
    infoInk = Color(0xFF3E5A73),
    okBg = Color(0xFFE7EFEC),
    okInk = Color(0xFF3F5A52),
    warnBg = Color(0xFFF2ECE3),
    warnInk = Color(0xFF6B5A43),
    dangerBg = Color(0xFFF4E9E6),
    dangerInk = Color(0xFF7A3F35),
)

val LocalEignaColors = staticCompositionLocalOf { DarkExtended }

val EignaTypography = Typography(
    headlineMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 24.sp,
        lineHeight = 30.sp,
        letterSpacing = (-0.4).sp,
    ),
    titleLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 19.sp,
        lineHeight = 24.sp,
        letterSpacing = (-0.2).sp,
    ),
    titleMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 15.sp,
        lineHeight = 20.sp,
    ),
    bodyMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 14.sp,
        lineHeight = 20.sp,
    ),
    bodySmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 12.sp,
        lineHeight = 16.sp,
    ),
    labelMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Medium,
        fontSize = 12.sp,
        lineHeight = 16.sp,
    ),
    labelSmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Medium,
        fontSize = 11.sp,
        lineHeight = 14.sp,
    ),
)

fun parseHexColorOrNull(hex: String?): Color? {
    val clean = hex?.trim()?.removePrefix("#").orEmpty()
    if (clean.length != 6) return null
    val rgb = clean.toLongOrNull(16) ?: return null
    return Color((0xFF000000L or rgb).toInt())
}

@Composable
fun EignaTheme(
    darkTheme: Boolean = true,
    orgBrandTheme: BrandThemePalette? = null,
    applyOrgBrandTheme: Boolean = true,
    content: @Composable () -> Unit,
) {
    val base = if (darkTheme) DarkExtended else LightExtended
    val customAccent = if (applyOrgBrandTheme) parseHexColorOrNull(orgBrandTheme?.accent) else null
    val effectiveAccent = customAccent ?: base.accent
    val effectiveAccentInk = if (effectiveAccent.luminance() > 0.5f) Color(0xFF0B0C0E) else Color(0xFFFFFFFF)

    val extended = base.copy(
        accent = effectiveAccent,
        accentInk = effectiveAccentInk,
    )

    val colorScheme = if (darkTheme) {
        darkColorScheme(
            primary = extended.accent,
            onPrimary = extended.accentInk,
            secondary = extended.infoInk,
            onSecondary = extended.canvas,
            background = extended.canvas,
            onBackground = extended.ink,
            surface = extended.surface1,
            onSurface = extended.ink,
            surfaceVariant = extended.surface2,
            onSurfaceVariant = extended.soft,
            outline = extended.hairlineStrong,
            outlineVariant = extended.hairline,
            error = extended.dangerInk,
            onError = extended.canvas,
        )
    } else {
        lightColorScheme(
            primary = extended.accent,
            onPrimary = extended.accentInk,
            secondary = extended.infoInk,
            onSecondary = extended.surface1,
            background = extended.canvas,
            onBackground = extended.ink,
            surface = extended.surface1,
            onSurface = extended.ink,
            surfaceVariant = extended.surface2,
            onSurfaceVariant = extended.soft,
            outline = extended.hairlineStrong,
            outlineVariant = extended.hairline,
            error = extended.dangerInk,
            onError = extended.surface1,
        )
    }

    CompositionLocalProvider(LocalEignaColors provides extended) {
        MaterialTheme(
            colorScheme = colorScheme,
            typography = EignaTypography,
            content = content,
        )
    }
}
