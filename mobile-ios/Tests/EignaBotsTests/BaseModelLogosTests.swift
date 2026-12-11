import XCTest
@testable import EignaBots

final class BaseModelLogosTests: XCTestCase {
    func testParseModelsResponseExtractsTopLevelAndHardwareBaseModels() throws {
        let json = """
        {
          "data": [
            {
              "id": "eigna-edel-mm-ncm-v1",
              "name": "Edel Multimodal NCM",
              "kind": "finance",
              "version": "v1-ncm-wsp-timesfm25",
              "status": "ready",
              "base_models": ["Gemma-4-E4B", "TimesFM-2.5", "gemma-4-e4b"]
            },
            {
              "id": "eigna-coding-v2",
              "name": "Coding Specialist",
              "kind": "coding",
              "version": "v2",
              "status": "ready",
              "hardware": {
                "gpu_name": "NVIDIA H200",
                "machine_id": "node-1",
                "vram_used_gb": 22.0,
                "vram_total_gb": 141.0,
                "precision": "BF16",
                "bits_per_weight": 16.0,
                "quantization": "bf16",
                "base_models": ["Qwen4-35B-A3B"]
              }
            },
            {
              "id": "eigna-legacy-qwen4",
              "name": "Legacy Qwen4",
              "kind": "general",
              "version": "v1-timesfm25",
              "status": "ready"
            }
          ]
        }
        """
        let models = try EignaAPIClient.parseModelsResponse(from: Data(json.utf8))
        XCTAssertEqual(models.count, 3)

        let edel = try XCTUnwrap(models.first(where: { $0.id == "eigna-edel-mm-ncm-v1" }))
        XCTAssertEqual(edel.resolvedBaseModels, ["Gemma-4-E4B", "TimesFM-2.5"])

        let coding = try XCTUnwrap(models.first(where: { $0.id == "eigna-coding-v2" }))
        XCTAssertEqual(coding.resolvedBaseModels, ["Qwen4-35B-A3B"])

        let legacy = try XCTUnwrap(models.first(where: { $0.id == "eigna-legacy-qwen4" }))
        XCTAssertEqual(legacy.resolvedBaseModels, ["TimesFM-2.5", "Qwen4-35B-A3B"])
    }

    func testFallbackInferenceAndFamilyMapping() {
        let inferredCases: [(String, String, [String])] = [
            ("eigna-gemma4-timesfm25", "v1", ["Gemma-4", "TimesFM-2.5"]),
            ("eigna-deepseek-coder", "v1", ["DeepSeek"]),
            ("eigna-kimi-analyst", "v1", ["Kimi"]),
            ("eigna-ergo-v1", "v1", ["Ergo"]),
            ("eigna-glm-v1", "v1", ["GLM"]),
            ("eigna-muse-v1", "v1", ["Muse"]),
            ("eigna-legal-v1", "v1.4", []),
        ]
        for (id, version, expected) in inferredCases {
            let item = EignaModelItem(
                id: id,
                name: id,
                kind: "company",
                status: .ready,
                version: version,
                tier: .company
            )
            XCTAssertEqual(item.resolvedBaseModels, expected, "Failed inference for \(id)")
        }

        XCTAssertEqual(BaseModelFamily.from(baseModelName: "Qwen4-35B-A3B"), .qwen)
        XCTAssertEqual(BaseModelFamily.from(baseModelName: "Gemma-4-E4B"), .gemma)
        XCTAssertEqual(BaseModelFamily.from(baseModelName: "TimesFM-2.5"), .timesFm)
        XCTAssertEqual(BaseModelFamily.from(baseModelName: "DeepSeek-V3"), .deepSeek)
        XCTAssertEqual(BaseModelFamily.from(baseModelName: "Kimi-K2"), .kimi)
        XCTAssertEqual(BaseModelFamily.from(baseModelName: "Ergo-2"), .ergo)
        XCTAssertEqual(BaseModelFamily.from(baseModelName: "GLM-4.5"), .glm)
        XCTAssertEqual(BaseModelFamily.from(baseModelName: "Muse-1"), .muse)
        XCTAssertEqual(BaseModelFamily.from(baseModelName: "Custom-Unknown"), .generic)
    }
}
