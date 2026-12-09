import Foundation

public struct OnePasswordReference: Equatable, Hashable, Sendable, Identifiable {
    public var id: String { rawValue }
    public let vault: String
    public let item: String
    public let section: String?
    public let field: String

    public var rawValue: String {
        if let section {
            return "op://\(vault)/\(item)/\(section)/\(field)"
        }
        return "op://\(vault)/\(item)/\(field)"
    }

    public var displaySummary: String {
        "\(vault) / \(item) · \(field)"
    }
}

public enum OnePasswordRefError: Error, Equatable, LocalizedError, Sendable {
    case invalidScheme
    case invalidSegmentCount
    case invalidCharacters
    case pathTraversal

    public var errorDescription: String? {
        switch self {
        case .invalidScheme:
            return "Reference must start with op://"
        case .invalidSegmentCount:
            return "Use op://<vault>/<item>/<field> or op://<vault>/<item>/<section>/<field>."
        case .invalidCharacters:
            return "Reference contains whitespace or disallowed characters."
        case .pathTraversal:
            return "Path traversal segments are not allowed in op:// references."
        }
    }
}

/// Pure parser, validator, and secret redactor for 1Password `op://` secret references.
/// Zero raw secret material is ever stored in chat transcripts or logs.
public enum OnePasswordRef {
    private static let maxSegmentLength = 128

    public static func parse(_ raw: String) throws -> OnePasswordReference {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard trimmed.lowercased().hasPrefix("op://") else {
            throw OnePasswordRefError.invalidScheme
        }
        let body = String(trimmed.dropFirst(5))
        guard !body.isEmpty else {
            throw OnePasswordRefError.invalidSegmentCount
        }
        if body.contains("?") || body.contains("#") || body.contains("\\") {
            throw OnePasswordRefError.invalidCharacters
        }
        for scalar in body.unicodeScalars where scalar.value <= 0x1F || scalar.value == 0x7F {
            throw OnePasswordRefError.invalidCharacters
        }

        let segments = body.split(separator: "/", omittingEmptySubsequences: false).map(String.init)
        guard segments.count == 3 || segments.count == 4 else {
            throw OnePasswordRefError.invalidSegmentCount
        }

        for segment in segments {
            let clean = segment.trimmingCharacters(in: .whitespaces)
            if clean.isEmpty || clean.count > maxSegmentLength {
                throw OnePasswordRefError.invalidCharacters
            }
            if clean == "." || clean == ".." || clean.contains("..") {
                throw OnePasswordRefError.pathTraversal
            }
            if clean.contains(where: { $0.isNewline }) {
                throw OnePasswordRefError.invalidCharacters
            }
        }

        if segments.count == 3 {
            return OnePasswordReference(
                vault: segments[0],
                item: segments[1],
                section: nil,
                field: segments[2]
            )
        } else {
            return OnePasswordReference(
                vault: segments[0],
                item: segments[1],
                section: segments[2],
                field: segments[3]
            )
        }
    }

    public static func isValid(_ raw: String) -> Bool {
        (try? parse(raw)) != nil
    }

    /// Extracts all valid `op://` references mentioned inside text (metadata-only discovery).
    public static func extractReferences(from text: String) -> [OnePasswordReference] {
        let pattern = "op://[^\\s\"'<>`]+"
        guard let regex = try? NSRegularExpression(pattern: pattern) else { return [] }
        let range = NSRange(text.startIndex..<text.endIndex, in: text)
        var seen = Set<String>()
        var result: [OnePasswordReference] = []
        for match in regex.matches(in: text, range: range) {
            guard let swiftRange = Range(match.range, in: text) else { continue }
            var candidate = String(text[swiftRange])
            while let last = candidate.last, [",", ".", ";", ")", "]"].contains(last) {
                candidate.removeLast()
            }
            if let ref = try? parse(candidate), seen.insert(ref.rawValue).inserted {
                result.append(ref)
            }
        }
        return result
    }

    /// Redacts raw inline secrets (Stripe keys, GitHub PATs, Slack tokens, generic Bearer/API secrets)
    /// while leaving safe `op://vault/item/field` pointers intact.
    public static func redactSecrets(in text: String) -> String {
        guard !text.isEmpty else { return text }
        let patterns: [String] = [
            "\\b(?:sk|rk|pk)_(?:live|test)_[A-Za-z0-9]{12,}\\b",
            "\\b(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{20,}\\b",
            "\\bgithub_pat_[A-Za-z0-9_]{20,}\\b",
            "\\bxox[baprs]-[A-Za-z0-9-]{12,}\\b",
            "\\blin_api_[A-Za-z0-9]{16,}\\b",
            "\\beigna_(?:pq1_)?[A-Za-z0-9_-]{16,}\\b",
            "(?i)(Bearer\\s+)[A-Za-z0-9._~+/=-]{16,}",
            "\\bops_[A-Za-z0-9_-]{20,}\\b",
        ]
        var output = text
        for pattern in patterns {
            guard let regex = try? NSRegularExpression(pattern: pattern) else { continue }
            let range = NSRange(output.startIndex..<output.endIndex, in: output)
            if pattern.contains("(Bearer") {
                output = regex.stringByReplacingMatches(in: output, range: range, withTemplate: "$1[REDACTED]")
            } else {
                output = regex.stringByReplacingMatches(in: output, range: range, withTemplate: "[REDACTED]")
            }
        }
        return output
    }
}
