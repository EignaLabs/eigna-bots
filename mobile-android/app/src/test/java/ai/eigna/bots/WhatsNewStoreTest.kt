package ai.eigna.bots

import ai.eigna.bots.core.WhatsNewStore
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class WhatsNewStoreTest {

    @Test
    fun featureReleaseGate_allowsOnlyMinorAndMajorNeverPatch() {
        assertTrue(WhatsNewStore.isFeatureRelease("0.21.0"))
        assertTrue(WhatsNewStore.isFeatureRelease("0.20.0"))
        assertTrue(WhatsNewStore.isFeatureRelease("0.19.0"))
        assertTrue(WhatsNewStore.isFeatureRelease("0.18.0"))
        assertTrue(WhatsNewStore.isFeatureRelease("v0.17.0"))
        assertTrue(WhatsNewStore.isFeatureRelease("1.0.0"))
        assertTrue(WhatsNewStore.isFeatureRelease("2.1.0"))

        assertFalse(WhatsNewStore.isFeatureRelease("0.21.2"))
        assertFalse(WhatsNewStore.isFeatureRelease("0.21.1"))
        assertFalse(WhatsNewStore.isFeatureRelease("0.20.1"))
        assertFalse(WhatsNewStore.isFeatureRelease("0.19.1"))
        assertFalse(WhatsNewStore.isFeatureRelease("0.18.1"))
        assertFalse(WhatsNewStore.isFeatureRelease("0.17.1"))
        assertFalse(WhatsNewStore.isFeatureRelease("0.16.1"))
        assertFalse(WhatsNewStore.isFeatureRelease("1.2.3"))
        assertFalse(WhatsNewStore.isFeatureRelease("invalid"))
    }

    @Test
    fun shouldShowFeatureModal_enforcesLoginGateAndSeenVersionAndSemverRule() {
        // Minor release unseen & logged in -> SHOW
        assertTrue(
            WhatsNewStore.shouldShowFeatureModal(
                currentVersion = "0.21.0",
                lastSeenVersion = "0.20.0",
                isLoggedIn = true,
            ),
        )

        // Never behind mandatory login gate
        assertFalse(
            WhatsNewStore.shouldShowFeatureModal(
                currentVersion = "0.21.0",
                lastSeenVersion = null,
                isLoggedIn = false,
            ),
        )

        // Never repeats once seen
        assertFalse(
            WhatsNewStore.shouldShowFeatureModal(
                currentVersion = "0.21.0",
                lastSeenVersion = "0.21.0",
                isLoggedIn = true,
            ),
        )
        assertFalse(
            WhatsNewStore.shouldShowFeatureModal(
                currentVersion = "v0.21.0",
                lastSeenVersion = "0.21.0",
                isLoggedIn = true,
            ),
        )

        // Patch release NEVER shows modal even if hasSpotlight=true is forced
        assertFalse(
            WhatsNewStore.shouldShowFeatureModal(
                currentVersion = "0.21.2",
                lastSeenVersion = null,
                isLoggedIn = true,
                hasSpotlight = true,
            ),
        )
        assertFalse(
            WhatsNewStore.shouldShowFeatureModal(
                currentVersion = "0.21.1",
                lastSeenVersion = null,
                isLoggedIn = true,
                hasSpotlight = true,
            ),
        )
        assertFalse(
            WhatsNewStore.shouldShowFeatureModal(
                currentVersion = "0.20.1",
                lastSeenVersion = null,
                isLoggedIn = true,
                hasSpotlight = true,
            ),
        )
    }

    @Test
    fun spotlightAndChangelog_includeAllRequiredVersionsInOrder() {
        val v024 = WhatsNewStore.activeSpotlightFor("0.24.0")
        assertNotNull(v024)
        assertEquals("0.24.0", v024!!.version)
        assertEquals("0.24.0", WhatsNewStore.CURRENT_APP_VERSION)
        assertEquals("0.24.0", WhatsNewStore.FEATURE_SPOTLIGHTS.first().version)
        assertNotNull(WhatsNewStore.activeSpotlightFor("0.22.0"))
        assertNull(WhatsNewStore.activeSpotlightFor("0.22.2"))
        assertNull(WhatsNewStore.activeSpotlightFor("0.22.1"))
        assertNull(WhatsNewStore.activeSpotlightFor("0.21.2"))
        assertNull(WhatsNewStore.activeSpotlightFor("0.21.1"))
        assertNull(WhatsNewStore.activeSpotlightFor("0.20.1"))
        assertNull(WhatsNewStore.activeSpotlightFor("0.19.1"))
        assertNull(WhatsNewStore.activeSpotlightFor("0.18.1"))
        assertNull(WhatsNewStore.activeSpotlightFor("0.17.1"))

        val versions = WhatsNewStore.RELEASE_CHANGELOG.map { it.version }
        assertEquals(listOf("0.24.0", "0.23.0", "0.22.2", "0.22.1", "0.22.0", "0.21.2", "0.21.1", "0.21.0", "0.20.1", "0.20.0", "0.19.0", "0.18.1", "0.18.0", "0.17.1", "0.17.0", "0.16.1", "0.16.0"), versions)
    }

    @Test
    fun clipboardAssetClassifier_handlesAllAssetKindsAndFormatsSizes() {
        assertEquals(
            ai.eigna.bots.ui.screens.ClipboardAssetKind.IMAGE,
            ai.eigna.bots.ui.screens.ClipboardAssetClassifier.classify("hero.png"),
        )
        assertEquals(
            ai.eigna.bots.ui.screens.ClipboardAssetKind.VIDEO,
            ai.eigna.bots.ui.screens.ClipboardAssetClassifier.classify("walkthrough.mp4"),
        )
        assertEquals(
            ai.eigna.bots.ui.screens.ClipboardAssetKind.AUDIO,
            ai.eigna.bots.ui.screens.ClipboardAssetClassifier.classify("memo.mp3"),
        )
        assertEquals(
            ai.eigna.bots.ui.screens.ClipboardAssetKind.DOCUMENT,
            ai.eigna.bots.ui.screens.ClipboardAssetClassifier.classify("plan.pdf"),
        )
        assertEquals("PDF", ai.eigna.bots.ui.screens.ClipboardAssetClassifier.badgeLabel("plan.pdf"))
        assertEquals("FILE", ai.eigna.bots.ui.screens.ClipboardAssetClassifier.badgeLabel("README"))
        assertEquals("512 B", ai.eigna.bots.ui.screens.ClipboardAssetClassifier.formatByteSize(512))
        assertEquals("1.5 KB", ai.eigna.bots.ui.screens.ClipboardAssetClassifier.formatByteSize(1536))
        assertEquals("2.0 MB", ai.eigna.bots.ui.screens.ClipboardAssetClassifier.formatByteSize(2L * 1024L * 1024L))
    }
}
