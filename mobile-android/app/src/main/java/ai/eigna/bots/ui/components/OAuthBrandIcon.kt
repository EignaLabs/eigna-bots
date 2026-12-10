package ai.eigna.bots.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import ai.eigna.bots.ui.theme.LocalEignaColors

/**
 * Supported native mobile OAuth sign-in providers matching `app.eigna.ai` and iOS.
 */
enum class OAuthProvider(
    val id: String,
    val buttonLabel: String,
) {
    GOOGLE("google", "Continue with Google"),
    APPLE("apple", "Continue with Apple"),
    MICROSOFT("microsoft", "Continue with Microsoft"),
    GITHUB("github", "Continue with GitHub"),
}

/**
 * Official vector brand marks for Google, Apple, Microsoft, and GitHub sign-in buttons.
 */
@Composable
fun OAuthBrandIcon(
    provider: OAuthProvider,
    modifier: Modifier = Modifier,
    size: Dp = 20.dp,
    tint: Color = LocalEignaColors.current.ink,
) {
    Canvas(modifier = modifier.size(size)) {
        val sx = this.size.width / 24f
        val sy = this.size.height / 24f
        when (provider) {
            OAuthProvider.GOOGLE -> drawGoogleMark(sx, sy)
            OAuthProvider.APPLE -> drawAppleMark(sx, sy, tint)
            OAuthProvider.MICROSOFT -> drawMicrosoftMark()
            OAuthProvider.GITHUB -> drawGitHubMark(sx, sy, tint)
        }
    }
}

private fun androidx.compose.ui.graphics.drawscope.DrawScope.drawGoogleMark(sx: Float, sy: Float) {
    // Blue (#4285F4)
    val blue = Path().apply {
        moveTo(22.56f * sx, 12.25f * sy)
        cubicTo(22.56f * sx, 11.47f * sy, 22.49f * sx, 10.72f * sy, 22.36f * sx, 10.0f * sy)
        lineTo(12.0f * sx, 10.0f * sy)
        lineTo(12.0f * sx, 14.26f * sy)
        lineTo(17.92f * sx, 14.26f * sy)
        cubicTo(17.66f * sx, 15.63f * sy, 16.88f * sx, 16.79f * sy, 15.71f * sx, 17.57f * sy)
        lineTo(15.71f * sx, 20.34f * sy)
        lineTo(19.28f * sx, 20.34f * sy)
        cubicTo(21.36f * sx, 18.42f * sy, 22.56f * sx, 15.6f * sy, 22.56f * sx, 12.25f * sy)
        close()
    }
    drawPath(blue, color = Color(0xFF4285F4))

    // Green (#34A853)
    val green = Path().apply {
        moveTo(12.0f * sx, 23.0f * sy)
        cubicTo(14.97f * sx, 23.0f * sy, 17.46f * sx, 22.02f * sy, 19.28f * sx, 20.34f * sy)
        lineTo(15.71f * sx, 17.57f * sy)
        cubicTo(14.73f * sx, 18.23f * sy, 13.48f * sx, 18.63f * sy, 12.0f * sx, 18.63f * sy)
        cubicTo(9.14f * sx, 18.63f * sy, 6.71f * sx, 16.7f * sy, 5.84f * sx, 14.1f * sy)
        lineTo(2.18f * sx, 14.1f * sy)
        lineTo(2.18f * sx, 16.94f * sy)
        cubicTo(3.99f * sx, 20.53f * sy, 7.7f * sx, 23.0f * sy, 12.0f * sx, 23.0f * sy)
        close()
    }
    drawPath(green, color = Color(0xFF34A853))

    // Yellow (#FBBC05)
    val yellow = Path().apply {
        moveTo(5.84f * sx, 14.09f * sy)
        cubicTo(5.62f * sx, 13.43f * sy, 5.49f * sx, 12.73f * sy, 5.49f * sx, 12.0f * sy)
        cubicTo(5.49f * sx, 11.27f * sy, 5.62f * sx, 10.57f * sy, 5.84f * sx, 9.91f * sy)
        lineTo(5.84f * sx, 7.07f * sy)
        lineTo(2.18f * sx, 7.07f * sy)
        cubicTo(1.43f * sx, 8.55f * sy, 1.0f * sx, 10.22f * sy, 1.0f * sx, 12.0f * sy)
        cubicTo(1.0f * sx, 13.78f * sy, 1.43f * sx, 15.45f * sy, 2.18f * sx, 16.93f * sy)
        lineTo(5.03f * sx, 14.71f * sy)
        lineTo(5.84f * sx, 14.09f * sy)
        close()
    }
    drawPath(yellow, color = Color(0xFFFBBC05))

    // Red (#EA4335)
    val red = Path().apply {
        moveTo(12.0f * sx, 5.38f * sy)
        cubicTo(13.62f * sx, 5.38f * sy, 15.06f * sx, 5.94f * sy, 16.21f * sx, 7.02f * sy)
        lineTo(19.36f * sx, 3.87f * sy)
        cubicTo(17.45f * sx, 2.09f * sy, 14.97f * sx, 1.0f * sy, 12.0f * sx, 1.0f * sy)
        cubicTo(7.7f * sx, 1.0f * sy, 3.99f * sx, 3.47f * sy, 2.18f * sx, 7.07f * sy)
        lineTo(5.84f * sx, 9.91f * sy)
        cubicTo(6.71f * sx, 7.31f * sy, 9.14f * sx, 5.38f * sy, 12.0f * sx, 5.38f * sy)
        close()
    }
    drawPath(red, color = Color(0xFFEA4335))
}

private fun androidx.compose.ui.graphics.drawscope.DrawScope.drawMicrosoftMark() {
    val w = size.width
    val h = size.height
    val inset = w * (1f / 21f)
    val gap = w * (2f / 21f)
    val cellW = (w - inset * 2f - gap) / 2f
    val cellH = (h - inset * 2f - gap) / 2f
    val cell = Size(cellW, cellH)

    drawRect(Color(0xFFF25022), topLeft = Offset(inset, inset), size = cell)
    drawRect(Color(0xFF7FBA00), topLeft = Offset(inset + cellW + gap, inset), size = cell)
    drawRect(Color(0xFF00A4EF), topLeft = Offset(inset, inset + cellH + gap), size = cell)
    drawRect(Color(0xFFFFB900), topLeft = Offset(inset + cellW + gap, inset + cellH + gap), size = cell)
}

private fun androidx.compose.ui.graphics.drawscope.DrawScope.drawAppleMark(sx: Float, sy: Float, tint: Color) {
    // Official Apple silhouette (24x24 viewBox)
    val body = Path().apply {
        moveTo(16.365f * sx, 1.43f * sy)
        cubicTo(15.236f * sx, 1.56f * sy, 13.86f * sx, 2.21f * sy, 13.06f * sx, 3.15f * sy)
        cubicTo(12.35f * sx, 3.98f * sy, 11.73f * sx, 5.32f * sy, 11.9f * sx, 6.59f * sy)
        cubicTo(13.16f * sx, 6.69f * sy, 14.45f * sx, 5.95f * sy, 15.22f * sx, 5.01f * sy)
        cubicTo(15.96f * sx, 4.12f * sy, 16.52f * sx, 2.83f * sy, 16.365f * sx, 1.43f * sy)
        close()

        moveTo(19.95f * sx, 17.56f * sy)
        cubicTo(19.44f * sx, 18.71f * sy, 19.2f * sx, 19.23f * sy, 18.55f * sx, 20.22f * sy)
        cubicTo(17.64f * sx, 21.6f * sy, 16.36f * sx, 23.33f * sy, 14.78f * sx, 23.34f * sy)
        cubicTo(13.38f * sx, 23.36f * sy, 13.02f * sx, 22.43f * sy, 11.12f * sx, 22.44f * sy)
        cubicTo(9.22f * sx, 22.45f * sy, 8.82f * sx, 23.36f * sy, 7.42f * sx, 23.35f * sy)
        cubicTo(5.84f * sx, 23.33f * sy, 4.62f * sx, 21.78f * sy, 3.71f * sx, 20.4f * sy)
        cubicTo(1.17f * sx, 16.53f * sy, 0.9f * sx, 11.99f * sy, 2.47f * sx, 9.57f * sy)
        cubicTo(3.58f * sx, 7.86f * sy, 5.34f * sx, 6.86f * sy, 6.99f * sx, 6.86f * sy)
        cubicTo(8.67f * sx, 6.86f * sy, 9.73f * sx, 7.79f * sy, 11.12f * sx, 7.79f * sy)
        cubicTo(12.47f * sx, 7.79f * sy, 13.29f * sx, 6.86f * sy, 15.24f * sx, 6.86f * sy)
        cubicTo(16.71f * sx, 6.86f * sy, 18.27f * sx, 7.66f * sy, 19.38f * sx, 9.05f * sy)
        cubicTo(15.74f * sx, 11.05f * sy, 16.33f * sx, 16.25f * sy, 19.95f * sx, 17.56f * sy)
        close()
    }
    drawPath(body, color = tint)
}

private fun androidx.compose.ui.graphics.drawscope.DrawScope.drawGitHubMark(sx: Float, sy: Float, tint: Color) {
    // Official GitHub Invertocat silhouette (24x24 viewBox)
    val path = Path().apply {
        moveTo(12.0f * sx, 0.297f * sy)
        cubicTo(5.37f * sx, 0.297f * sy, 0.0f * sx, 5.67f * sy, 0.0f * sx, 12.297f * sy)
        cubicTo(0.0f * sx, 17.6f * sy, 3.438f * sx, 22.097f * sy, 8.205f * sx, 23.682f * sy)
        cubicTo(8.805f * sx, 23.792f * sy, 9.025f * sx, 23.422f * sy, 9.025f * sx, 23.095f * sy)
        cubicTo(9.025f * sx, 22.805f * sy, 9.015f * sx, 22.04f * sy, 9.01f * sx, 21.052f * sy)
        cubicTo(5.672f * sx, 21.777f * sy, 4.962f * sx, 19.442f * sy, 4.962f * sx, 19.442f * sy)
        cubicTo(4.416f * sx, 18.056f * sy, 3.629f * sx, 17.742f * sy, 3.629f * sx, 17.742f * sy)
        cubicTo(2.542f * sx, 16.999f * sy, 3.711f * sx, 17.072f * sy, 3.711f * sx, 17.072f * sy)
        cubicTo(4.916f * sx, 17.157f * sy, 5.549f * sx, 18.31f * sy, 5.549f * sx, 18.31f * sy)
        cubicTo(6.619f * sx, 20.145f * sy, 8.358f * sx, 19.615f * sy, 9.065f * sx, 19.42f * sy)
        cubicTo(9.174f * sx, 18.645f * sy, 9.484f * sx, 18.115f * sy, 9.825f * sx, 17.81f * sy)
        cubicTo(7.16f * sx, 17.507f * sy, 4.358f * sx, 16.477f * sy, 4.358f * sx, 11.883f * sy)
        cubicTo(4.358f * sx, 10.573f * sy, 4.826f * sx, 9.503f * sy, 5.605f * sx, 8.663f * sy)
        cubicTo(5.48f * sx, 8.356f * sy, 5.065f * sx, 7.122f * sy, 5.722f * sx, 5.489f * sy)
        cubicTo(5.722f * sx, 5.489f * sy, 6.739f * sx, 5.163f * sy, 9.022f * sx, 6.72f * sy)
        cubicTo(9.99f * sx, 6.451f * sy, 11.025f * sx, 6.316f * sy, 12.025f * sx, 6.316f * sy)
        cubicTo(13.025f * sx, 6.316f * sy, 14.06f * sx, 6.451f * sy, 15.028f * sx, 6.72f * sy)
        cubicTo(17.309f * sx, 5.163f * sy, 18.326f * sx, 5.489f * sy, 18.326f * sx, 5.489f * sy)
        cubicTo(18.983f * sx, 7.122f * sy, 18.569f * sx, 8.356f * sy, 18.445f * sx, 8.663f * sy)
        cubicTo(19.225f * sx, 9.503f * sy, 19.69f * sx, 10.573f * sy, 19.69f * sx, 11.883f * sy)
        cubicTo(19.69f * sx, 16.489f * sy, 16.885f * sx, 17.503f * sy, 14.212f * sx, 17.798f * sy)
        cubicTo(14.642f * sx, 18.168f * sy, 15.025f * sx, 18.898f * sy, 15.025f * sx, 20.02f * sy)
        cubicTo(15.025f * sx, 21.622f * sy, 15.01f * sx, 22.714f * sy, 15.01f * sx, 23.095f * sy)
        cubicTo(15.01f * sx, 23.425f * sy, 15.228f * sx, 23.799f * sy, 15.838f * sx, 23.681f * sy)
        cubicTo(20.598f * sx, 22.094f * sy, 24.0f * sx, 17.597f * sy, 24.0f * sx, 12.297f * sy)
        cubicTo(24.0f * sx, 5.67f * sy, 18.627f * sx, 0.297f * sy, 12.0f * sx, 0.297f * sy)
        close()
    }
    drawPath(path, color = tint)
}
