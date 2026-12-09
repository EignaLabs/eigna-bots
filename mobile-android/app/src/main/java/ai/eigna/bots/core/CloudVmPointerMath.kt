package ai.eigna.bots.core

import kotlin.math.min
import kotlin.math.roundToInt

/**
 * Centered letterbox rectangle where a `vmWidth x vmHeight` framebuffer renders under
 * ContentScale.Fit inside a `renderedWidth x renderedHeight` viewport.
 */
data class ContainFitRect(
    val offsetX: Double,
    val offsetY: Double,
    val drawWidth: Double,
    val drawHeight: Double,
)

data class VmPoint(
    val x: Int,
    val y: Int,
)

/**
 * Exact Cloud VM aspect-fit pointer mapping matching Desktop GPUI `scale_screen_pointer_contain`
 * and iOS SwiftUI `CloudVmPointerMath`.
 */
object CloudVmPointerMath {
    const val DEFAULT_SCREEN_WIDTH: Int = 1280
    const val DEFAULT_SCREEN_HEIGHT: Int = 800

    fun containFitRect(
        renderedWidth: Double,
        renderedHeight: Double,
        vmWidth: Double,
        vmHeight: Double,
    ): ContainFitRect? {
        if (!renderedWidth.isFinite() ||
            !renderedHeight.isFinite() ||
            !vmWidth.isFinite() ||
            !vmHeight.isFinite() ||
            renderedWidth <= 1.0 ||
            renderedHeight <= 1.0 ||
            vmWidth <= 0.0 ||
            vmHeight <= 0.0
        ) {
            return null
        }
        val scale = min(renderedWidth / vmWidth, renderedHeight / vmHeight)
        if (!scale.isFinite() || scale <= 0.0) {
            return null
        }
        val drawWidth = vmWidth * scale
        val drawHeight = vmHeight * scale
        return ContainFitRect(
            offsetX = (renderedWidth - drawWidth) * 0.5,
            offsetY = (renderedHeight - drawHeight) * 0.5,
            drawWidth = drawWidth,
            drawHeight = drawHeight,
        )
    }

    /**
     * Maps a touch point in viewport coordinates into `[0, vmWidth - 1] x [0, vmHeight - 1]`.
     * Returns `null` when the tap lands inside dead letterbox margins outside the VM screen.
     */
    fun scaleCloudVmPointerContain(
        localX: Double,
        localY: Double,
        renderedWidth: Double,
        renderedHeight: Double,
        vmWidth: Int,
        vmHeight: Int,
    ): VmPoint? {
        if (!localX.isFinite() || !localY.isFinite()) return null
        val rect = containFitRect(
            renderedWidth = renderedWidth,
            renderedHeight = renderedHeight,
            vmWidth = vmWidth.toDouble(),
            vmHeight = vmHeight.toDouble(),
        ) ?: return null

        if (localX < rect.offsetX ||
            localX > rect.offsetX + rect.drawWidth ||
            localY < rect.offsetY ||
            localY > rect.offsetY + rect.drawHeight
        ) {
            return null
        }

        val nx = ((localX - rect.offsetX) / rect.drawWidth).coerceIn(0.0, 1.0)
        val ny = ((localY - rect.offsetY) / rect.drawHeight).coerceIn(0.0, 1.0)
        val maxX = (vmWidth - 1).coerceAtLeast(0)
        val maxY = (vmHeight - 1).coerceAtLeast(0)
        return VmPoint(
            x = (nx * maxX).roundToInt(),
            y = (ny * maxY).roundToInt(),
        )
    }
}
