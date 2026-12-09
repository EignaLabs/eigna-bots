package ai.eigna.bots

import ai.eigna.bots.core.CloudVmPointerMath
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

class CloudVmPointerMathTest {

    @Test
    fun containFitRect_computesCenteredLetterboxBarsForPortraitViewport() {
        val rect = CloudVmPointerMath.containFitRect(
            renderedWidth = 400.0,
            renderedHeight = 800.0,
            vmWidth = 1280.0,
            vmHeight = 800.0,
        )
        assertNotNull(rect)
        rect!!
        assertEquals(0.0, rect.offsetX, 0.001)
        assertEquals(275.0, rect.offsetY, 0.001)
        assertEquals(400.0, rect.drawWidth, 0.001)
        assertEquals(250.0, rect.drawHeight, 0.001)
    }

    @Test
    fun containFitRect_computesCenteredPillarboxBarsForUltrawideViewport() {
        val rect = CloudVmPointerMath.containFitRect(
            renderedWidth = 2000.0,
            renderedHeight = 800.0,
            vmWidth = 1280.0,
            vmHeight = 800.0,
        )
        assertNotNull(rect)
        rect!!
        assertEquals(360.0, rect.offsetX, 0.001)
        assertEquals(0.0, rect.offsetY, 0.001)
        assertEquals(1280.0, rect.drawWidth, 0.001)
        assertEquals(800.0, rect.drawHeight, 0.001)
    }

    @Test
    fun scalePointer_mapsCenterAndCornersAccuratelyAndRejectsDeadLetterboxBars() {
        // Portrait viewport 400x800 showing 1280x800 -> image occupies y in [275, 525]
        assertNull(
            CloudVmPointerMath.scaleCloudVmPointerContain(
                localX = 200.0,
                localY = 100.0, // inside top black bar
                renderedWidth = 400.0,
                renderedHeight = 800.0,
                vmWidth = 1280,
                vmHeight = 800,
            ),
        )
        assertNull(
            CloudVmPointerMath.scaleCloudVmPointerContain(
                localX = 200.0,
                localY = 600.0, // inside bottom black bar
                renderedWidth = 400.0,
                renderedHeight = 800.0,
                vmWidth = 1280,
                vmHeight = 800,
            ),
        )

        val topLeft = CloudVmPointerMath.scaleCloudVmPointerContain(
            localX = 0.0,
            localY = 275.0,
            renderedWidth = 400.0,
            renderedHeight = 800.0,
            vmWidth = 1280,
            vmHeight = 800,
        )
        assertEquals(0, topLeft?.x)
        assertEquals(0, topLeft?.y)

        val center = CloudVmPointerMath.scaleCloudVmPointerContain(
            localX = 200.0,
            localY = 400.0,
            renderedWidth = 400.0,
            renderedHeight = 800.0,
            vmWidth = 1280,
            vmHeight = 800,
        )
        assertEquals(640, center?.x)
        assertEquals(400, center?.y)

        val bottomRight = CloudVmPointerMath.scaleCloudVmPointerContain(
            localX = 400.0,
            localY = 525.0,
            renderedWidth = 400.0,
            renderedHeight = 800.0,
            vmWidth = 1280,
            vmHeight = 800,
        )
        assertEquals(1279, bottomRight?.x)
        assertEquals(799, bottomRight?.y)
    }

    @Test
    fun containFitRect_rejectsInvalidOrNonFiniteDimensions() {
        assertNull(CloudVmPointerMath.containFitRect(0.0, 800.0, 1280.0, 800.0))
        assertNull(CloudVmPointerMath.containFitRect(400.0, Double.NaN, 1280.0, 800.0))
        assertNull(CloudVmPointerMath.containFitRect(400.0, 800.0, -10.0, 800.0))
    }
}
