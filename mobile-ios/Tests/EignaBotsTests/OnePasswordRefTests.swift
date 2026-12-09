import XCTest
@testable import EignaBots

final class OnePasswordRefTests: XCTestCase {
    func testParseThreeAndFourSegmentReferences() throws {
        let three = try OnePasswordRef.parse("op://Engineering/Stripe-Live/credential")
        XCTAssertEqual(three.vault, "Engineering")
        XCTAssertEqual(three.item, "Stripe-Live")
        XCTAssertNil(three.section)
        XCTAssertEqual(three.field, "credential")
        XCTAssertEqual(three.rawValue, "op://Engineering/Stripe-Live/credential")

        let four = try OnePasswordRef.parse("op://Prod/WhatsApp/API/access_token")
        XCTAssertEqual(four.vault, "Prod")
        XCTAssertEqual(four.item, "WhatsApp")
        XCTAssertEqual(four.section, "API")
        XCTAssertEqual(four.field, "access_token")
    }

    func testRejectsMalformedAndTraversalReferences() {
        XCTAssertThrowsError(try OnePasswordRef.parse("https://1password.com/secret")) { err in
            XCTAssertEqual(err as? OnePasswordRefError, .invalidScheme)
        }
        XCTAssertThrowsError(try OnePasswordRef.parse("op://Vault/OnlyTwo")) { err in
            XCTAssertEqual(err as? OnePasswordRefError, .invalidSegmentCount)
        }
        XCTAssertThrowsError(try OnePasswordRef.parse("op://Vault/../Secret/key")) { err in
            XCTAssertEqual(err as? OnePasswordRefError, .pathTraversal)
        }
        XCTAssertThrowsError(try OnePasswordRef.parse("op://Vault/Item/field?leak=1")) { err in
            XCTAssertEqual(err as? OnePasswordRefError, .invalidCharacters)
        }
    }

    func testExtractAndRedactPreservesPointersOnly() {
        let input = "Use op://Engineering/Stripe-Live/credential, never sk_live_1234567890abcdef1234 or ghp_abcdefghijklmnopqrstuvwxyz123456 or Bearer eyJhbGciOiJIUzI1NiJ9.payload.sig."
        let refs = OnePasswordRef.extractReferences(from: input)
        XCTAssertEqual(refs.count, 1)
        XCTAssertEqual(refs.first?.rawValue, "op://Engineering/Stripe-Live/credential")

        let redacted = OnePasswordRef.redactSecrets(in: input)
        XCTAssertTrue(redacted.contains("op://Engineering/Stripe-Live/credential"))
        XCTAssertFalse(redacted.contains("sk_live_"))
        XCTAssertFalse(redacted.contains("ghp_"))
        XCTAssertFalse(redacted.contains("eyJhbGci"))
        XCTAssertTrue(redacted.contains("[REDACTED]"))
    }
}
