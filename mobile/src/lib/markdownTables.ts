/**
 * Lightweight, zero-dependency Markdown table block parser for ChatScreen.
 * Splits assistant replies into interleaved text and structured table blocks so
 * `| Col | Col |` pipe tables render as crisp bordered table cards instead of raw pipes.
 */

export type TableColumnAlign = "left" | "center" | "right";

export interface MarkdownTableBlock {
  type: "table";
  headers: string[];
  alignments: TableColumnAlign[];
  rows: string[][];
}

export interface MarkdownTextBlock {
  type: "text";
  text: string;
}

export type MarkdownMessageBlock = MarkdownTextBlock | MarkdownTableBlock;

function splitTableRowCells(line: string): string[] {
  const trimmed = line.trim();
  const stripped = trimmed
    .replace(/^\|/, "")
    .replace(/\|$/, "");
  const cells: string[] = [];
  let buf = "";
  for (let i = 0; i < stripped.length; i += 1) {
    const ch = stripped[i];
    if (ch === "\\" && i + 1 < stripped.length && stripped[i + 1] === "|") {
      buf += "|";
      i += 1;
      continue;
    }
    if (ch === "|") {
      cells.push(buf.trim());
      buf = "";
    } else {
      buf += ch;
    }
  }
  cells.push(buf.trim());
  return cells;
}

function parseSeparatorRow(line: string): TableColumnAlign[] | null {
  if (!line.includes("|") && !line.includes("-")) return null;
  const cells = splitTableRowCells(line);
  if (cells.length === 0) return null;
  const alignments: TableColumnAlign[] = [];
  for (const cell of cells) {
    const clean = cell.trim();
    if (!/^:?-{3,}:?$/.test(clean)) {
      return null;
    }
    const left = clean.startsWith(":");
    const right = clean.endsWith(":");
    if (left && right) alignments.push("center");
    else if (right) alignments.push("right");
    else alignments.push("left");
  }
  return alignments;
}

function looksLikeTableLine(line: string): boolean {
  const trimmed = line.trim();
  return trimmed.length > 0 && trimmed.includes("|");
}

/**
 * Parses `content` into ordered text and Markdown pipe-table blocks.
 * Skips pipe lines inside fenced code blocks (` ``` `).
 */
export function parseMarkdownMessageBlocks(
  content: string
): MarkdownMessageBlock[] {
  if (!content) return [];
  const lines = content.split(/\r?\n/);
  const blocks: MarkdownMessageBlock[] = [];
  let textLines: string[] = [];
  let inCodeFence = false;

  const flushText = () => {
    if (textLines.length === 0) return;
    const joined = textLines.join("\n");
    if (joined.trim().length > 0) {
      blocks.push({ type: "text", text: joined });
    }
    textLines = [];
  };

  let i = 0;
  while (i < lines.length) {
    const line = lines[i];
    if (line.trim().startsWith("```")) {
      inCodeFence = !inCodeFence;
      textLines.push(line);
      i += 1;
      continue;
    }

    if (!inCodeFence && i + 1 < lines.length && looksLikeTableLine(line)) {
      const alignments = parseSeparatorRow(lines[i + 1]);
      const headers = alignments ? splitTableRowCells(line) : null;
      if (
        alignments &&
        headers &&
        headers.length >= 2 &&
        headers.length === alignments.length
      ) {
        flushText();
        const rows: string[][] = [];
        i += 2;
        while (i < lines.length && looksLikeTableLine(lines[i])) {
          if (lines[i].trim().startsWith("```")) break;
          const rawCells = splitTableRowCells(lines[i]);
          const normalized = headers.map((_, colIdx) => rawCells[colIdx] ?? "");
          rows.push(normalized);
          i += 1;
        }
        blocks.push({
          type: "table",
          headers,
          alignments,
          rows,
        });
        continue;
      }
    }

    textLines.push(line);
    i += 1;
  }

  flushText();
  return blocks;
}
