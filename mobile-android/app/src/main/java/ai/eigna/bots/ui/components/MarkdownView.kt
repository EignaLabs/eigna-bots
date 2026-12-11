package ai.eigna.bots.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import ai.eigna.bots.ui.theme.LocalEignaColors

private sealed interface MarkdownBlock {
    data class Paragraph(val text: String) : MarkdownBlock
    data class Heading(val level: Int, val text: String) : MarkdownBlock
    data class Bullet(val text: String) : MarkdownBlock
    data class CodeBlock(val language: String, val code: String) : MarkdownBlock
    data class Table(val headers: List<String>, val rows: List<List<String>>) : MarkdownBlock
}

private fun parseMarkdownBlocks(raw: String): List<MarkdownBlock> {
    val lines = raw.replace("\r\n", "\n").split('\n')
    val blocks = mutableListOf<MarkdownBlock>()
    var i = 0
    while (i < lines.size) {
        val line = lines[i]
        val trimmed = line.trim()
        if (trimmed.isEmpty()) {
            i++
            continue
        }
        if (trimmed.startsWith("```")) {
            val lang = trimmed.removePrefix("```").trim()
            val codeBuf = mutableListOf<String>()
            i++
            while (i < lines.size && !lines[i].trim().startsWith("```")) {
                codeBuf += lines[i]
                i++
            }
            if (i < lines.size) i++
            blocks += MarkdownBlock.CodeBlock(language = lang, code = codeBuf.joinToString("\n"))
            continue
        }
        // Markdown table detection: header row + separator row
        if (trimmed.contains('|') && i + 1 < lines.size && isTableSeparator(lines[i + 1])) {
            val headers = splitTableRow(trimmed)
            i += 2
            val rows = mutableListOf<List<String>>()
            while (i < lines.size && lines[i].trim().contains('|') && lines[i].trim().isNotEmpty()) {
                rows += splitTableRow(lines[i])
                i++
            }
            blocks += MarkdownBlock.Table(headers = headers, rows = rows)
            continue
        }
        if (trimmed.startsWith("### ")) {
            blocks += MarkdownBlock.Heading(3, trimmed.removePrefix("### ").trim())
            i++
            continue
        }
        if (trimmed.startsWith("## ")) {
            blocks += MarkdownBlock.Heading(2, trimmed.removePrefix("## ").trim())
            i++
            continue
        }
        if (trimmed.startsWith("# ")) {
            blocks += MarkdownBlock.Heading(1, trimmed.removePrefix("# ").trim())
            i++
            continue
        }
        if (trimmed.startsWith("- ") || trimmed.startsWith("* ")) {
            blocks += MarkdownBlock.Bullet(trimmed.drop(2).trim())
            i++
            continue
        }
        val para = mutableListOf(line)
        i++
        while (i < lines.size) {
            val next = lines[i].trim()
            if (next.isEmpty() || next.startsWith("```") || next.startsWith("#") || next.startsWith("- ") || next.startsWith("* ") ||
                (next.contains('|') && i + 1 < lines.size && isTableSeparator(lines[i + 1]))
            ) {
                break
            }
            para += lines[i]
            i++
        }
        blocks += MarkdownBlock.Paragraph(para.joinToString("\n"))
    }
    return blocks
}

private fun isTableSeparator(line: String): Boolean {
    val clean = line.trim().trim('|').trim()
    if (clean.isEmpty()) return false
    return clean.split('|').all { cell ->
        val c = cell.trim()
        c.isNotEmpty() && c.all { it == '-' || it == ':' || it == ' ' } && c.contains('-')
    }
}

private fun splitTableRow(line: String): List<String> =
    line.trim().trim('|').split('|').map { it.trim() }

private fun renderInlineMarkdown(text: String, codeBg: Color, codeInk: Color): AnnotatedString =
    buildAnnotatedString {
        var i = 0
        while (i < text.length) {
            when {
                text.startsWith("**", i) -> {
                    val end = text.indexOf("**", i + 2)
                    if (end > i + 2) {
                        pushStyle(SpanStyle(fontWeight = FontWeight.SemiBold))
                        append(text.substring(i + 2, end))
                        pop()
                        i = end + 2
                    } else {
                        append(text[i])
                        i++
                    }
                }
                text[i] == '`' -> {
                    val end = text.indexOf('`', i + 1)
                    if (end > i + 1) {
                        pushStyle(
                            SpanStyle(
                                fontFamily = FontFamily.Monospace,
                                background = codeBg,
                                color = codeInk,
                                fontSize = 12.5.sp,
                            ),
                        )
                        append(" ${text.substring(i + 1, end)} ")
                        pop()
                        i = end + 1
                    } else {
                        append(text[i])
                        i++
                    }
                }
                text[i] == '*' -> {
                    val end = text.indexOf('*', i + 1)
                    if (end > i + 1) {
                        pushStyle(SpanStyle(fontStyle = FontStyle.Italic))
                        append(text.substring(i + 1, end))
                        pop()
                        i = end + 1
                    } else {
                        append(text[i])
                        i++
                    }
                }
                else -> {
                    append(text[i])
                    i++
                }
            }
        }
    }

/**
 * Native Jetpack Compose Markdown renderer supporting headings, bold/italic/inline code,
 * bullet lists, fenced code blocks, and Markdown tables.
 */
@Composable
fun MarkdownView(
    markdown: String,
    textColor: Color = LocalEignaColors.current.ink,
    modifier: Modifier = Modifier,
) {
    val colors = LocalEignaColors.current
    val blocks = parseMarkdownBlocks(markdown)

    SelectionContainer {
        Column(
            modifier = modifier,
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
        blocks.forEach { block ->
            when (block) {
                is MarkdownBlock.Heading -> {
                    val style = when (block.level) {
                        1 -> MaterialTheme.typography.titleLarge
                        2 -> MaterialTheme.typography.titleMedium
                        else -> MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.SemiBold)
                    }
                    Text(
                        text = renderInlineMarkdown(block.text, colors.surface3, colors.ink),
                        style = style,
                        color = textColor,
                    )
                }
                is MarkdownBlock.Paragraph -> {
                    Text(
                        text = renderInlineMarkdown(block.text, colors.surface3, colors.ink),
                        style = MaterialTheme.typography.bodyMedium,
                        color = textColor,
                    )
                }
                is MarkdownBlock.Bullet -> {
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        Text(text = "•", style = MaterialTheme.typography.bodyMedium, color = colors.muted)
                        Text(
                            text = renderInlineMarkdown(block.text, colors.surface3, colors.ink),
                            style = MaterialTheme.typography.bodyMedium,
                            color = textColor,
                        )
                    }
                }
                is MarkdownBlock.CodeBlock -> {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .background(colors.canvas)
                            .border(1.dp, colors.hairline, RoundedCornerShape(10.dp))
                            .padding(10.dp),
                    ) {
                        if (block.language.isNotBlank()) {
                            Text(
                                text = block.language,
                                style = MaterialTheme.typography.labelSmall,
                                color = colors.muted,
                                modifier = Modifier.padding(bottom = 4.dp),
                            )
                        }
                        Text(
                            text = block.code,
                            style = MaterialTheme.typography.bodySmall.copy(
                                fontFamily = FontFamily.Monospace,
                                lineHeight = 17.sp,
                            ),
                            color = colors.soft,
                            modifier = Modifier.horizontalScroll(rememberScrollState()),
                        )
                    }
                }
                is MarkdownBlock.Table -> {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .background(colors.surface1)
                            .border(1.dp, colors.hairline, RoundedCornerShape(10.dp))
                            .horizontalScroll(rememberScrollState()),
                    ) {
                        Row(
                            modifier = Modifier
                                .background(colors.surface2)
                                .padding(horizontal = 10.dp, vertical = 7.dp),
                            horizontalArrangement = Arrangement.spacedBy(16.dp),
                        ) {
                            block.headers.forEach { h ->
                                Text(
                                    text = h,
                                    style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
                                    color = colors.ink,
                                )
                            }
                        }
                        block.rows.forEach { row ->
                            HorizontalDivider(color = colors.hairline)
                            Row(
                                modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                                horizontalArrangement = Arrangement.spacedBy(16.dp),
                            ) {
                                row.forEach { cell ->
                                    Text(
                                        text = cell,
                                        style = MaterialTheme.typography.bodySmall,
                                        color = colors.soft,
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
        }
    }
}
