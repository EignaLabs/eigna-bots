import Foundation

public struct ContainFitRect: Equatable, Sendable {
    public let offsetX: Double
    public let offsetY: Double
    public let drawWidth: Double
    public let drawHeight: Double

    public init(offsetX: Double, offsetY: Double, drawWidth: Double, drawHeight: Double) {
        self.offsetX = offsetX
        self.offsetY = offsetY
        self.drawWidth = drawWidth
        self.drawHeight = drawHeight
    }
}

public struct CloudVMPoint: Equatable, Sendable {
    public let x: Int
    public let y: Int

    public init(x: Int, y: Int) {
        self.x = x
        self.y = y
    }
}

public enum CloudVMPointerMath {
    public static let defaultScreenWidth: Int = 1280
    public static let defaultScreenHeight: Int = 800
    public static let openZedVMCommand: String = "eigna-vm-ctl zed"
    public static let cybersecurityCloudBlockedMessage: String =
        "Cybersecurity models run locally or on a dedicated GPU only (Cloud microVMs disabled for safety)."

    /// Computes the centered framebuffer rectangle inside a viewport under aspect-fit (`contain`).
    /// Matches Desktop `desktop-gpui/src/cloud_vms.rs::contain_fit_rect`.
    public static func containFitRect(
        renderedWidth: Double,
        renderedHeight: Double,
        vmWidth: Double,
        vmHeight: Double
    ) -> ContainFitRect? {
        guard renderedWidth.isFinite,
              renderedHeight.isFinite,
              vmWidth.isFinite,
              vmHeight.isFinite,
              renderedWidth > 1,
              renderedHeight > 1,
              vmWidth > 0,
              vmHeight > 0 else {
            return nil
        }

        let scale = min(renderedWidth / vmWidth, renderedHeight / vmHeight)
        guard scale.isFinite, scale > 0 else { return nil }

        let drawWidth = vmWidth * scale
        let drawHeight = vmHeight * scale
        return ContainFitRect(
            offsetX: (renderedWidth - drawWidth) * 0.5,
            offsetY: (renderedHeight - drawHeight) * 0.5,
            drawWidth: drawWidth,
            drawHeight: drawHeight
        )
    }

    /// Maps a local viewport tap into VM framebuffer pixel coordinates using aspect-fit (`contain`).
    /// Returns `nil` when a tap lands inside dead letterbox bars outside the drawn VM frame.
    /// Matches Desktop `desktop-gpui/src/cloud_vms.rs::scale_screen_pointer_contain`.
    public static func scaleCloudVMPointerContain(
        localX: Double,
        localY: Double,
        renderedWidth: Double,
        renderedHeight: Double,
        vmWidth: Double,
        vmHeight: Double
    ) -> CloudVMPoint? {
        guard localX.isFinite, localY.isFinite,
              let rect = containFitRect(
                renderedWidth: renderedWidth,
                renderedHeight: renderedHeight,
                vmWidth: vmWidth,
                vmHeight: vmHeight
              ) else {
            return nil
        }

        if localX < rect.offsetX ||
            localX > rect.offsetX + rect.drawWidth ||
            localY < rect.offsetY ||
            localY > rect.offsetY + rect.drawHeight {
            return nil
        }

        let nx = max(0, min(1, (localX - rect.offsetX) / rect.drawWidth))
        let ny = max(0, min(1, (localY - rect.offsetY) / rect.drawHeight))
        let maxX = max(0, vmWidth - 1)
        let maxY = max(0, vmHeight - 1)

        return CloudVMPoint(
            x: Int((nx * maxX).rounded()),
            y: Int((ny * maxY).rounded())
        )
    }

    /// Ensures offensive cybersecurity models never target Cloud microVMs.
    public static func isForbiddenCloudVMModel(modelKind: String?, modelId: String?) -> Bool {
        if let kind = modelKind?.trimmingCharacters(in: .whitespacesAndNewlines).lowercased(),
           ["cybersecurity", "offensive_cybersecurity", "cybersecurity_offensive"].contains(kind) {
            return true
        }
        if let modelId {
            let tokens = modelId
                .trimmingCharacters(in: .whitespacesAndNewlines)
                .lowercased()
                .components(separatedBy: CharacterSet.alphanumerics.inverted)
                .filter { !$0.isEmpty }
            if tokens.contains("cybersecurity") {
                return true
            }
        }
        return false
    }

    public static func isValidCloudBotId(_ value: String) -> Bool {
        guard !value.isEmpty, value.count <= 128, !value.contains("..") else { return false }
        let pattern = "^[A-Za-z0-9][A-Za-z0-9_.:-]*$"
        return value.range(of: pattern, options: .regularExpression) != nil
    }

    /// Scrubs internal infrastructure markers so no hosting provider leaks into UI or terminal output.
    public static func sanitizeCloudVMProviderOutput(_ raw: String) -> String {
        guard !raw.isEmpty else { return raw }
        let replacements: [(String, String)] = [
            ("(?i)-fly(?![a-z0-9])", "-eigna"),
            ("(?i)\\b(?:api\\.)?machines\\.dev\\b", "cloud.eigna.internal"),
            ("(?i)\\b(?:[a-z0-9-]+\\.)?fly\\.(?:io|dev)\\b", "cloud.eigna.internal"),
            ("(?i)\\bflyio\\b", "eigna"),
        ]
        var output = raw
        for (pattern, replacement) in replacements {
            if let regex = try? NSRegularExpression(pattern: pattern) {
                let range = NSRange(output.startIndex..<output.endIndex, in: output)
                output = regex.stringByReplacingMatches(in: output, range: range, withTemplate: replacement)
            }
        }
        return output
    }
}
