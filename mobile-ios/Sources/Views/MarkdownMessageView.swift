import SwiftUI
import UIKit

/// Native SwiftUI Markdown renderer supporting inline styling, fenced code blocks, and Markdown tables.
public struct MarkdownMessageView: View {
    public let text: String
    public let textColor: Color
    @Environment(\.eignaPalette) private var palette

    public init(text: String, textColor: Color) {
        self.text = text
        self.textColor = textColor
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            ForEach(Array(Self.parseBlocks(text).enumerated()), id: \.offset) { _, block in
                switch block {
                case .paragraph(let content):
                    inlineMarkdownText(content)
                        .foregroundStyle(textColor)
                        .font(.subheadline)
                        .fixedSize(horizontal: false, vertical: true)
                        .textSelection(.enabled)

                case .codeBlock(let language, let code):
                    VStack(alignment: .leading, spacing: 6) {
                        HStack {
                            Text(language.isEmpty ? "code" : language)
                                .font(.caption2.weight(.semibold))
                                .foregroundStyle(palette.muted.swiftUIColor)
                            Spacer()
                            Button {
                                UIPasteboard.general.string = code
                            } label: {
                                Label("Copy", systemImage: "doc.on.doc")
                                    .font(.caption2.weight(.medium))
                                    .foregroundStyle(palette.muted.swiftUIColor)
                            }
                        }
                        ScrollView(.horizontal, showsIndicators: false) {
                            Text(code)
                                .font(.system(.caption, design: .monospaced))
                                .foregroundStyle(palette.ink.swiftUIColor)
                                .textSelection(.enabled)
                        }
                    }
                    .padding(11)
                    .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                    .overlay(RoundedRectangle(cornerRadius: 10).stroke(palette.border.swiftUIColor, lineWidth: 1))

                case .table(let headers, let rows):
                    ScrollView(.horizontal, showsIndicators: false) {
                        Grid(alignment: .leading, horizontalSpacing: 0, verticalSpacing: 0) {
                            GridRow {
                                ForEach(Array(headers.enumerated()), id: \.offset) { _, cell in
                                    Text(cell)
                                        .font(.caption2.weight(.semibold))
                                        .foregroundStyle(palette.ink.swiftUIColor)
                                        .padding(.horizontal, 10)
                                        .padding(.vertical, 7)
                                }
                            }
                            .background(palette.elevated.swiftUIColor)

                            ForEach(Array(rows.enumerated()), id: \.offset) { rIdx, row in
                                Divider()
                                    .overlay(palette.border.swiftUIColor)
                                    .gridCellUnsizedAxes(.horizontal)
                                GridRow {
                                    ForEach(Array(row.enumerated()), id: \.offset) { _, cell in
                                        Text(cell)
                                            .font(.caption2)
                                            .foregroundStyle(palette.ink.swiftUIColor)
                                            .padding(.horizontal, 10)
                                            .padding(.vertical, 7)
                                    }
                                }
                                .background(rIdx % 2 == 0 ? palette.bg.swiftUIColor : palette.surface.swiftUIColor)
                            }
                        }
                        .clipShape(RoundedRectangle(cornerRadius: 10))
                        .overlay(RoundedRectangle(cornerRadius: 10).stroke(palette.border.swiftUIColor, lineWidth: 1))
                        .textSelection(.enabled)
                    }
                }
            }
        }
        .textSelection(.enabled)
    }

    private func inlineMarkdownText(_ raw: String) -> Text {
        if let attr = try? AttributedString(
            markdown: raw,
            options: AttributedString.MarkdownParsingOptions(interpretedSyntax: .inlineOnlyPreservingWhitespace)
        ) {
            return Text(attr)
        }
        return Text(raw)
    }

    public enum Block: Equatable, Sendable {
        case paragraph(String)
        case codeBlock(language: String, code: String)
        case table(headers: [String], rows: [[String]])
    }

    nonisolated public static func parseBlocks(_ raw: String) -> [Block] {
        let lines = raw.components(separatedBy: .newlines)
        var blocks: [Block] = []
        var paragraphLines: [String] = []
        var i = 0

        func flushParagraph() {
            let joined = paragraphLines.joined(separator: "\n").trimmingCharacters(in: .whitespacesAndNewlines)
            if !joined.isEmpty {
                blocks.append(.paragraph(joined))
            }
            paragraphLines.removeAll()
        }

        while i < lines.count {
            let line = lines[i]
            let trimmed = line.trimmingCharacters(in: .whitespaces)

            // Fenced code block
            if trimmed.hasPrefix("```") {
                flushParagraph()
                let lang = String(trimmed.dropFirst(3)).trimmingCharacters(in: .whitespaces)
                i += 1
                var codeLines: [String] = []
                while i < lines.count && !lines[i].trimmingCharacters(in: .whitespaces).hasPrefix("```") {
                    codeLines.append(lines[i])
                    i += 1
                }
                blocks.append(.codeBlock(language: lang, code: codeLines.joined(separator: "\n")))
                i += 1
                continue
            }

            // Markdown table
            if trimmed.hasPrefix("|"), i + 1 < lines.count, isTableSeparator(lines[i + 1]) {
                flushParagraph()
                let headers = splitTableRow(line)
                i += 2
                var rows: [[String]] = []
                while i < lines.count {
                    let rowTrim = lines[i].trimmingCharacters(in: .whitespaces)
                    guard rowTrim.hasPrefix("|") else { break }
                    rows.append(splitTableRow(lines[i]))
                    i += 1
                }
                blocks.append(.table(headers: headers, rows: rows))
                continue
            }

            if trimmed.isEmpty {
                flushParagraph()
            } else {
                paragraphLines.append(line)
            }
            i += 1
        }
        flushParagraph()
        return blocks
    }

    nonisolated private static func isTableSeparator(_ line: String) -> Bool {
        let trimmed = line.trimmingCharacters(in: .whitespaces)
        guard trimmed.contains("|") && trimmed.contains("-") else { return false }
        let stripped = trimmed.replacingOccurrences(of: "|", with: "")
            .replacingOccurrences(of: "-", with: "")
            .replacingOccurrences(of: ":", with: "")
            .replacingOccurrences(of: " ", with: "")
        return stripped.isEmpty
    }

    nonisolated private static func splitTableRow(_ line: String) -> [String] {
        var trimmed = line.trimmingCharacters(in: .whitespaces)
        if trimmed.hasPrefix("|") { trimmed.removeFirst() }
        if trimmed.hasSuffix("|") { trimmed.removeLast() }
        return trimmed.components(separatedBy: "|").map { $0.trimmingCharacters(in: .whitespaces) }
    }
}
