import XCTest
@testable import EignaBots

final class CloudVMPointerMathTests: XCTestCase {
    func testContainFitRectPortraitLetterboxing() {
        let rect = CloudVMPointerMath.containFitRect(
            renderedWidth: 400,
            renderedHeight: 800,
            vmWidth: 1280,
            vmHeight: 800
        )
        XCTAssertNotNil(rect)
        XCTAssertEqual(rect?.drawWidth ?? -1, 400, accuracy: 0.01)
        XCTAssertEqual(rect?.drawHeight ?? -1, 250, accuracy: 0.01)
        XCTAssertEqual(rect?.offsetX ?? -1, 0, accuracy: 0.01)
        XCTAssertEqual(rect?.offsetY ?? -1, 275, accuracy: 0.01)
    }

    func testContainFitRectRejectsInvalidDimensions() {
        XCTAssertNil(CloudVMPointerMath.containFitRect(renderedWidth: 0, renderedHeight: 500, vmWidth: 1280, vmHeight: 800))
        XCTAssertNil(CloudVMPointerMath.containFitRect(renderedWidth: 400, renderedHeight: 1, vmWidth: 1280, vmHeight: 800))
        XCTAssertNil(CloudVMPointerMath.containFitRect(renderedWidth: 400, renderedHeight: 400, vmWidth: 0, vmHeight: 800))
        XCTAssertNil(CloudVMPointerMath.containFitRect(renderedWidth: .nan, renderedHeight: 400, vmWidth: 1280, vmHeight: 800))
    }

    func testPointerScalingInsideFrameAndDeadLetterbox() {
        // 400x800 viewport containing 1280x800 VM -> drawn at y in [275, 525]
        // Top letterbox bar tap returns nil
        XCTAssertNil(CloudVMPointerMath.scaleCloudVMPointerContain(
            localX: 200, localY: 120,
            renderedWidth: 400, renderedHeight: 800,
            vmWidth: 1280, vmHeight: 800
        ))
        // Bottom letterbox bar tap returns nil
        XCTAssertNil(CloudVMPointerMath.scaleCloudVMPointerContain(
            localX: 200, localY: 600,
            renderedWidth: 400, renderedHeight: 800,
            vmWidth: 1280, vmHeight: 800
        ))
        // Center tap maps to center of 1280x800 framebuffer
        let center = CloudVMPointerMath.scaleCloudVMPointerContain(
            localX: 200, localY: 400,
            renderedWidth: 400, renderedHeight: 800,
            vmWidth: 1280, vmHeight: 800
        )
        XCTAssertEqual(center, CloudVMPoint(x: 640, y: 400))

        // Top-left corner of drawn image maps to (0, 0)
        let topLeft = CloudVMPointerMath.scaleCloudVMPointerContain(
            localX: 0, localY: 275,
            renderedWidth: 400, renderedHeight: 800,
            vmWidth: 1280, vmHeight: 800
        )
        XCTAssertEqual(topLeft, CloudVMPoint(x: 0, y: 0))

        // Bottom-right corner of drawn image maps to (1279, 799)
        let bottomRight = CloudVMPointerMath.scaleCloudVMPointerContain(
            localX: 400, localY: 525,
            renderedWidth: 400, renderedHeight: 800,
            vmWidth: 1280, vmHeight: 800
        )
        XCTAssertEqual(bottomRight, CloudVMPoint(x: 1279, y: 799))
    }

    func testSanitizeProviderOutputScrubsHostNames() {
        let dirty = "Linux 6.6.12-fly on api.machines.dev via app.fly.io (flyio)"
        let clean = CloudVMPointerMath.sanitizeCloudVMProviderOutput(dirty)
        XCTAssertFalse(clean.lowercased().contains("fly"))
        XCTAssertFalse(clean.lowercased().contains("machines.dev"))
        XCTAssertTrue(clean.contains("6.6.12-eigna"))
        XCTAssertTrue(clean.contains("cloud.eigna.internal"))
    }

    func testCybersecurityCloudVMGuard() {
        XCTAssertTrue(CloudVMPointerMath.isForbiddenCloudVMModel(modelKind: "cybersecurity", modelId: nil))
        XCTAssertTrue(CloudVMPointerMath.isForbiddenCloudVMModel(modelKind: nil, modelId: "org-cybersecurity-red"))
        XCTAssertFalse(CloudVMPointerMath.isForbiddenCloudVMModel(modelKind: "security", modelId: "eigna-security-blue"))
        XCTAssertFalse(CloudVMPointerMath.isForbiddenCloudVMModel(modelKind: "coding", modelId: "eigna-base"))
    }
}
