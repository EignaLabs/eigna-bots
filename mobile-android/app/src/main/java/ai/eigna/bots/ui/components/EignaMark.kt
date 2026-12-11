package ai.eigna.bots.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import ai.eigna.bots.ui.theme.LocalEignaColors
import coil.compose.SubcomposeAsyncImage

/**
 * Renders the official 7-crossing Eigna interference mark natively in Jetpack Compose Canvas.
 */
@Composable
fun EignaMark(
    modifier: Modifier = Modifier,
    height: Dp = 36.dp,
    tint: Color = LocalEignaColors.current.ink,
) {
    val width = height * (433.01f / 651.8f)
    Canvas(modifier = modifier.size(width = width, height = height)) {
        val sx = size.width / 433.01f
        val sy = size.height / 651.8f

        fun drawBand(x1: Float, y1: Float, x2: Float, y2: Float, x3: Float, y3: Float, x4: Float, y4: Float) {
            val path = Path().apply {
                moveTo(x1 * sx, y1 * sy)
                lineTo(x2 * sx, y2 * sy)
                lineTo(x3 * sx, y3 * sy)
                lineTo(x4 * sx, y4 * sy)
                close()
            }
            drawPath(path = path, color = tint)
        }

        drawBand(120.76f, 25.9f, 216.51f, 51.8f, 312.25f, 25.9f, 216.51f, 0f)
        drawBand(48.96f, 125.9f, 216.51f, 151.18f, 384.06f, 125.9f, 216.51f, 100.62f)
        drawBand(11.71f, 225.9f, 216.51f, 251.09f, 421.31f, 225.9f, 216.51f, 200.71f)
        drawBand(0f, 325.9f, 216.51f, 351.07f, 433.01f, 325.9f, 216.51f, 300.73f)
        drawBand(11.71f, 425.9f, 216.51f, 451.09f, 421.31f, 425.9f, 216.51f, 400.71f)
        drawBand(48.96f, 525.9f, 216.51f, 551.18f, 384.06f, 525.9f, 216.51f, 500.62f)
        drawBand(120.76f, 625.9f, 216.51f, 651.8f, 312.25f, 625.9f, 216.51f, 600f)
    }
}

@Composable
fun BotAvatarBadge(
    name: String,
    isGroup: Boolean = false,
    isOrchestrator: Boolean = false,
    size: Dp = 42.dp,
) {
    val colors = LocalEignaColors.current
    val initials = name.trim()
        .split(Regex("\\s+"))
        .filter { it.isNotEmpty() }
        .take(2)
        .joinToString("") { it.first().uppercase() }
        .ifEmpty { "EB" }

    val bg = when {
        isOrchestrator -> colors.accent
        isGroup -> colors.infoBg
        else -> colors.surface2
    }
    val fg = when {
        isOrchestrator -> colors.accentInk
        isGroup -> colors.infoInk
        else -> colors.ink
    }

    Box(
        modifier = Modifier
            .size(size)
            .clip(if (isGroup) RoundedCornerShape(12.dp) else CircleShape)
            .background(bg)
            .border(1.dp, colors.hairlineStrong, if (isGroup) RoundedCornerShape(12.dp) else CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        if (isOrchestrator) {
            EignaMark(height = size * 0.56f, tint = fg)
        } else {
            Text(
                text = initials,
                style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
                color = fg,
            )
        }
    }
}

@Composable
fun StatusPill(
    text: String,
    background: Color,
    foreground: Color,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier = modifier
            .clip(RoundedCornerShape(999.dp))
            .background(background)
            .padding(horizontal = 8.dp, vertical = 3.dp),
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.labelSmall,
            color = foreground,
            maxLines = 1,
        )
    }
}

/**
 * Crisp rounded-square company/organization logo slot that renders a custom brand logo
 * when available and always defaults to the official Eigna mark (never a blank box or initials).
 */
@Composable
fun OrgLogoBadge(
    logoUrl: String?,
    size: Dp = 18.dp,
    tint: Color = LocalEignaColors.current.ink,
    background: Color = LocalEignaColors.current.surface2,
    border: Color = LocalEignaColors.current.hairline,
    modifier: Modifier = Modifier,
) {
    val shape = RoundedCornerShape(4.dp)
    val cleanUrl = logoUrl?.trim()?.takeIf {
        it.startsWith("https://", ignoreCase = true) ||
            it.startsWith("http://", ignoreCase = true) ||
            it.startsWith("file://", ignoreCase = true)
    }

    Box(
        modifier = modifier
            .size(size)
            .clip(shape)
            .background(background)
            .border(1.dp, border, shape),
        contentAlignment = Alignment.Center,
    ) {
        if (cleanUrl != null) {
            SubcomposeAsyncImage(
                model = cleanUrl,
                contentDescription = "Organization logo",
                contentScale = ContentScale.Fit,
                modifier = Modifier.size(size),
                loading = {
                    EignaMark(height = (size - 4.dp).coerceAtLeast(10.dp), tint = tint)
                },
                error = {
                    EignaMark(height = (size - 4.dp).coerceAtLeast(10.dp), tint = tint)
                },
            )
        } else {
            EignaMark(height = (size - 4.dp).coerceAtLeast(10.dp), tint = tint)
        }
    }
}
