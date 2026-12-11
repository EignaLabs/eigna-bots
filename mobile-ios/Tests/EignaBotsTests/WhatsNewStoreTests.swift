import XCTest
@testable import EignaBots

final class WhatsNewStoreTests: XCTestCase {
    func testParseSemverValidAndInvalid() {
        XCTAssertEqual(WhatsNewStore.parseSemver("0.18.0"), SemVer(major: 0, minor: 18, patch: 0))
        XCTAssertEqual(WhatsNewStore.parseSemver("v0.17.1"), SemVer(major: 0, minor: 17, patch: 1))
        XCTAssertEqual(WhatsNewStore.parseSemver("2.0.0+build.42"), SemVer(major: 2, minor: 0, patch: 0))
        XCTAssertNil(WhatsNewStore.parseSemver("0.18"))
        XCTAssertNil(WhatsNewStore.parseSemver("not-a-version"))
    }

    func testStrictSemverModalGateMinorAndMajorOnly() {
        // Minor release 0.21.0 shows once when logged in and unseen
        XCTAssertTrue(WhatsNewStore.shouldShowFeatureModal(
            currentVersion: "0.21.0",
            lastSeenVersion: nil,
            isLoggedIn: true
        ))
        XCTAssertTrue(WhatsNewStore.shouldShowFeatureModal(
            currentVersion: "0.21.0",
            lastSeenVersion: "0.20.0",
            isLoggedIn: true
        ))

        // Major release shows when spotlight is available
        XCTAssertTrue(WhatsNewStore.shouldShowFeatureModal(
            currentVersion: "1.0.0",
            lastSeenVersion: "0.21.0",
            isLoggedIn: true,
            hasSpotlight: true
        ))

        // Patch releases MUST NEVER trigger the modal
        XCTAssertFalse(WhatsNewStore.shouldShowFeatureModal(
            currentVersion: "0.21.2",
            lastSeenVersion: "0.21.0",
            isLoggedIn: true,
            hasSpotlight: true
        ))
        XCTAssertFalse(WhatsNewStore.shouldShowFeatureModal(
            currentVersion: "0.21.1",
            lastSeenVersion: "0.21.0",
            isLoggedIn: true,
            hasSpotlight: true
        ))
        XCTAssertFalse(WhatsNewStore.shouldShowFeatureModal(
            currentVersion: "0.20.1",
            lastSeenVersion: "0.20.0",
            isLoggedIn: true,
            hasSpotlight: true
        ))
        XCTAssertNil(WhatsNewStore.activeSpotlight(for: "0.21.2"))
        XCTAssertNil(WhatsNewStore.activeSpotlight(for: "0.21.1"))
        XCTAssertNil(WhatsNewStore.activeSpotlight(for: "0.20.1"))

        // Never shown behind mandatory login gate
        XCTAssertFalse(WhatsNewStore.shouldShowFeatureModal(
            currentVersion: "0.21.0",
            lastSeenVersion: nil,
            isLoggedIn: false
        ))

        // Never shown twice after dismissal
        XCTAssertFalse(WhatsNewStore.shouldShowFeatureModal(
            currentVersion: "0.21.0",
            lastSeenVersion: "0.21.0",
            isLoggedIn: true
        ))
    }

    func testChangelogIncludesCurrentAndRecentVersions() {
        let versions = WhatsNewStore.releaseChangelog.map(\.version)
        XCTAssertEqual(versions.first, "0.24.0")
        XCTAssertTrue(versions.contains("0.22.2"))
        XCTAssertTrue(versions.contains("0.22.1"))
        XCTAssertTrue(versions.contains("0.22.0"))
        XCTAssertTrue(versions.contains("0.21.2"))
        XCTAssertTrue(versions.contains("0.21.1"))
        XCTAssertTrue(versions.contains("0.21.0"))
        XCTAssertTrue(versions.contains("0.20.1"))
        XCTAssertTrue(versions.contains("0.20.0"))
        XCTAssertTrue(versions.contains("0.19.0"))
        XCTAssertTrue(versions.contains("0.18.1"))
        XCTAssertTrue(versions.contains("0.18.0"))
        XCTAssertTrue(versions.contains("0.17.1"))
        XCTAssertTrue(versions.contains("0.17.0"))
        XCTAssertTrue(versions.contains("0.16.1"))
        XCTAssertTrue(versions.contains("0.16.0"))

        XCTAssertEqual(WhatsNewStore.currentAppVersion, "0.24.0")
        XCTAssertEqual(WhatsNewStore.featureSpotlights.first?.version, "0.24.0")
        XCTAssertNotNil(WhatsNewStore.activeSpotlight(for: "0.24.0"))
        XCTAssertNotNil(WhatsNewStore.activeSpotlight(for: "0.22.0"))
        XCTAssertNil(WhatsNewStore.activeSpotlight(for: "0.22.2"))
        XCTAssertNil(WhatsNewStore.activeSpotlight(for: "0.22.1"))
        XCTAssertNil(WhatsNewStore.activeSpotlight(for: "0.21.2"))
        XCTAssertNil(WhatsNewStore.activeSpotlight(for: "0.21.1"))
        XCTAssertNil(WhatsNewStore.activeSpotlight(for: "0.20.1"))
        XCTAssertNil(WhatsNewStore.activeSpotlight(for: "0.19.1"))
        XCTAssertNil(WhatsNewStore.activeSpotlight(for: "0.18.1"))

        let spotlight = WhatsNewStore.activeSpotlight(for: "0.23.0")
        XCTAssertEqual(spotlight?.heroAssetName, "WhatsNewV0230Hero")
    }

    func testClipboardAssetClassificationAndFormatting() {
        XCTAssertEqual(ClipboardAssetClassifier.classify(filename: "photo.heic"), .image)
        XCTAssertEqual(ClipboardAssetClassifier.classify(filename: "demo.mp4"), .video)
        XCTAssertEqual(ClipboardAssetClassifier.classify(filename: "voice.m4a"), .audio)
        XCTAssertEqual(ClipboardAssetClassifier.classify(filename: "quarterly.pdf"), .document)
        XCTAssertEqual(ClipboardAssetClassifier.badgeLabel(filename: "quarterly.pdf"), "PDF")
        XCTAssertEqual(ClipboardAssetClassifier.badgeLabel(filename: "README"), "FILE")
        XCTAssertEqual(ClipboardAssetClassifier.formatByteSize(512), "512 B")
        XCTAssertEqual(ClipboardAssetClassifier.formatByteSize(1536), "1.5 KB")
        XCTAssertEqual(ClipboardAssetClassifier.formatByteSize(2 * 1024 * 1024), "2.0 MB")
    }
}
