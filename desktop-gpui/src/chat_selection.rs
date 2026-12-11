//! Full-conversation drag-to-select, inline Markdown rendering, and clipboard formatting
//! for Eigna Bots chat threads.
//!
//! Renders user and Bot messages with native GPUI `WrappedLine` shaping so inline Markdown
//! (`**bold**`, `*italic*`, `` `code` ``, and `#` headings) and multi-message text selection
//! share the exact same glyph layout without offset drift or overflow.

use crate::theme::ui_mono_font_family;
use gpui::{
    actions, font as gpui_font, point, px, relative, size, App, AvailableSpace, Bounds,
    ContentMask, Element, ElementId, Font, GlobalElementId, Hsla, InspectorElementId, IntoElement,
    KeyBinding, LayoutId, Pixels, Point, SharedString, Style, TextAlign, TextRun, Window,
    WrappedLine,
};
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

actions!(
    eigna_chat_selection,
    [
        SelectAllConversation,
        CopyConversationSelection,
        ClearConversationSelection,
    ]
);

/// Pure shortcut specification for conversation selection across macOS, Linux, and Windows.
///
/// `ctrl-a` and `ctrl-c` are ALWAYS registered on every OS (including macOS) so `Ctrl+A` /
/// `Ctrl+C` select and copy the active conversation consistently on macOS, Linux, and Windows,
/// alongside native `cmd-a` / `cmd-c` on macOS.
pub fn chat_selection_shortcut_specs_for_os(is_macos: bool) -> Vec<(&'static str, &'static str)> {
    let mut specs = vec![
        ("ctrl-a", "SelectAllConversation"),
        ("ctrl-c", "CopyConversationSelection"),
        ("escape", "ClearConversationSelection"),
    ];
    if is_macos {
        specs.push(("cmd-a", "SelectAllConversation"));
        specs.push(("cmd-c", "CopyConversationSelection"));
    }
    specs
}

/// Builds GPUI [`KeyBinding`]s for conversation select-all, copy, and clear.
pub fn chat_selection_key_bindings() -> Vec<KeyBinding> {
    let mut bindings = vec![
        KeyBinding::new("ctrl-a", SelectAllConversation, None),
        KeyBinding::new("ctrl-c", CopyConversationSelection, None),
        KeyBinding::new("escape", ClearConversationSelection, None),
    ];
    #[cfg(target_os = "macos")]
    {
        bindings.push(KeyBinding::new("cmd-a", SelectAllConversation, None));
        bindings.push(KeyBinding::new("cmd-c", CopyConversationSelection, None));
    }
    bindings
}

/// Pure decision gate for `Cmd+A` / `Ctrl+A` conversation select-all.
///
/// Selects the entire conversation when the workspace is unlocked on `Route::Chat`, no modal is
/// blocking, and no focused text input holds non-empty text (so an empty focused composer still
/// lets `Cmd+A` / `Ctrl+A` select the whole conversation).
pub fn should_select_all_conversation(
    is_hq_approved: bool,
    is_chat_route: bool,
    has_blocking_modal: bool,
    focused_text_input_has_text: bool,
) -> bool {
    is_hq_approved && is_chat_route && !has_blocking_modal && !focused_text_input_has_text
}

/// Pure decision gate for `Cmd+C` / `Ctrl+C` conversation copy.
///
/// Copies the active conversation selection when the workspace is unlocked on `Route::Chat`,
/// no modal is blocking, no focused text input has an active non-empty selection, and the
/// active conversation has a non-empty selection (either partial drag or full-chat select-all).
pub fn should_copy_conversation_selection(
    is_hq_approved: bool,
    is_chat_route: bool,
    has_blocking_modal: bool,
    focused_text_input_has_selection: bool,
    has_chat_selection: bool,
) -> bool {
    is_hq_approved
        && is_chat_route
        && !has_blocking_modal
        && !focused_text_input_has_selection
        && has_chat_selection
}

/// Inline style classification for parsed chat message runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InlineStyle {
    Plain,
    Bold,
    Italic,
    Code,
}

/// Contiguous UTF-8 byte span inside [`ParsedMarkdownText::display_text`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyledSpan {
    pub byte_range: Range<usize>,
    pub style: InlineStyle,
}

/// Rendered display text (with Markdown syntax markers stripped) paired with contiguous spans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedMarkdownText {
    pub display_text: String,
    pub spans: Vec<StyledSpan>,
}

/// Parses inline Markdown (`**bold**`, `*italic*`, `` `code` ``, and ATX `#` headings) into
/// clean visible text and contiguous byte style spans.
///
/// Unclosed delimiters remain literal so math expressions (`2 * 3 = 6`) or partial code
/// snippets never drop characters.
pub fn parse_inline_markdown(raw: &str) -> ParsedMarkdownText {
    let mut display = String::with_capacity(raw.len());
    let mut spans: Vec<StyledSpan> = Vec::new();

    let push_span =
        |display: &mut String, spans: &mut Vec<StyledSpan>, text: &str, style: InlineStyle| {
            if text.is_empty() {
                return;
            }
            let start = display.len();
            display.push_str(text);
            let end = display.len();
            if let Some(last) = spans.last_mut() {
                if last.style == style && last.byte_range.end == start {
                    last.byte_range.end = end;
                    return;
                }
            }
            spans.push(StyledSpan {
                byte_range: start..end,
                style,
            });
        };

    let lines: Vec<&str> = raw.split('\n').collect();
    for (line_idx, line) in lines.iter().enumerate() {
        if line_idx > 0 {
            push_span(&mut display, &mut spans, "\n", InlineStyle::Plain);
        }

        // Strip leading ATX headings (`# ` through `###### `) and render the line bold.
        let trimmed_start = line.trim_start_matches(' ');
        let hash_count = trimmed_start.bytes().take_while(|&b| b == b'#').count();
        if (1..=6).contains(&hash_count) && trimmed_start.as_bytes().get(hash_count) == Some(&b' ')
        {
            let heading_body = trimmed_start[hash_count + 1..].trim();
            if !heading_body.is_empty() {
                parse_line_inline(
                    heading_body,
                    InlineStyle::Bold,
                    &mut display,
                    &mut spans,
                    &push_span,
                );
                continue;
            }
        }

        parse_line_inline(
            line,
            InlineStyle::Plain,
            &mut display,
            &mut spans,
            &push_span,
        );
    }

    ParsedMarkdownText {
        display_text: display,
        spans,
    }
}

fn parse_line_inline<F>(
    line: &str,
    default_style: InlineStyle,
    display: &mut String,
    spans: &mut Vec<StyledSpan>,
    push_span: &F,
) where
    F: Fn(&mut String, &mut Vec<StyledSpan>, &str, InlineStyle),
{
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut plain_start = 0usize;

    let flush_plain =
        |from: usize, to: usize, display: &mut String, spans: &mut Vec<StyledSpan>| {
            if to > from {
                push_span(display, spans, &line[from..to], default_style);
            }
        };

    while i < len {
        // Inline code: `...`
        if bytes[i] == b'`' {
            if let Some(rel_end) = line[i + 1..].find('`') {
                let code_content = &line[i + 1..i + 1 + rel_end];
                if !code_content.is_empty() {
                    flush_plain(plain_start, i, display, spans);
                    push_span(display, spans, code_content, InlineStyle::Code);
                    i = i + 1 + rel_end + 1;
                    plain_start = i;
                    continue;
                }
            }
            i += 1;
            continue;
        }

        // Bold: **...**
        if bytes[i] == b'*' && i + 1 < len && bytes[i + 1] == b'*' {
            let after_open = i + 2;
            if let Some(rel_end) = line[after_open..].find("**") {
                let inner = &line[after_open..after_open + rel_end];
                if !inner.is_empty() && !inner.starts_with(' ') && !inner.ends_with(' ') {
                    flush_plain(plain_start, i, display, spans);
                    // Preserve nested inline code inside bold if present.
                    if inner.contains('`') {
                        parse_line_inline(inner, InlineStyle::Bold, display, spans, push_span);
                    } else {
                        push_span(display, spans, inner, InlineStyle::Bold);
                    }
                    i = after_open + rel_end + 2;
                    plain_start = i;
                    continue;
                }
            }
            i += 2;
            continue;
        }

        // Italic: *...* (skip bullet markers like "* item" or spaces adjacent to *)
        if bytes[i] == b'*' {
            let after_open = i + 1;
            let starts_valid =
                after_open < len && bytes[after_open] != b' ' && bytes[after_open] != b'*';
            if starts_valid {
                if let Some(rel_end) = find_closing_single_asterisk(&line[after_open..]) {
                    let inner = &line[after_open..after_open + rel_end];
                    if !inner.is_empty() && !inner.ends_with(' ') {
                        flush_plain(plain_start, i, display, spans);
                        let style = if default_style == InlineStyle::Bold {
                            InlineStyle::Bold
                        } else {
                            InlineStyle::Italic
                        };
                        push_span(display, spans, inner, style);
                        i = after_open + rel_end + 1;
                        plain_start = i;
                        continue;
                    }
                }
            }
            i += 1;
            continue;
        }

        // Advance safely by full UTF-8 char width.
        let ch_len = line[i..].chars().next().map(char::len_utf8).unwrap_or(1);
        i += ch_len;
    }

    flush_plain(plain_start, len, display, spans);
}

fn find_closing_single_asterisk(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'*' {
            let prev_star = i > 0 && bytes[i - 1] == b'*';
            let next_star = i + 1 < bytes.len() && bytes[i + 1] == b'*';
            if !prev_star && !next_star {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

/// Converts a plain string into a single [`ParsedMarkdownText`] span (used for literal user bubbles).
pub fn plain_markdown_text(raw: &str) -> ParsedMarkdownText {
    let spans = if raw.is_empty() {
        Vec::new()
    } else {
        vec![StyledSpan {
            byte_range: 0..raw.len(),
            style: InlineStyle::Plain,
        }]
    };
    ParsedMarkdownText {
        display_text: raw.to_string(),
        spans,
    }
}

/// Column alignment parsed from a GFM Markdown table separator row (`:---`, `:---:`, `---:`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableColumnAlign {
    Left,
    Center,
    Right,
}

/// Parsed contiguous GitHub-Flavored Markdown table (`| Header | ... |` + `| :--- | ... |` + rows).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkdownTable {
    pub headers: Vec<String>,
    pub alignments: Vec<TableColumnAlign>,
    pub rows: Vec<Vec<String>>,
}

/// Top-level block inside an assistant chat message (inline Markdown text or structured table).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkdownBlock {
    Text(String),
    Table(MarkdownTable),
}

fn split_markdown_table_row(line: &str) -> Vec<String> {
    let trimmed = line.trim();
    let mut inner = trimmed;
    if let Some(rest) = inner.strip_prefix('|') {
        inner = rest;
    }
    if inner.ends_with('|') && !inner.ends_with("\\|") {
        inner = &inner[..inner.len() - 1];
    }

    let mut cells = Vec::new();
    let mut current = String::new();
    let mut chars = inner.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' && chars.peek() == Some(&'|') {
            chars.next();
            current.push('|');
        } else if ch == '|' {
            cells.push(current.trim().to_string());
            current.clear();
        } else {
            current.push(ch);
        }
    }
    cells.push(current.trim().to_string());
    cells
}

fn parse_table_separator_row(line: &str) -> Option<Vec<TableColumnAlign>> {
    let trimmed = line.trim();
    if !trimmed.contains('|') || !trimmed.contains('-') {
        return None;
    }
    let cells = split_markdown_table_row(trimmed);
    if cells.is_empty() {
        return None;
    }
    let mut alignments = Vec::with_capacity(cells.len());
    let mut saw_multi_dash = false;
    for cell in &cells {
        if cell.is_empty() {
            return None;
        }
        let left_colon = cell.starts_with(':');
        let right_colon = cell.ends_with(':');
        let core = cell.trim_start_matches(':').trim_end_matches(':');
        if core.is_empty() || !core.bytes().all(|b| b == b'-') {
            return None;
        }
        if core.len() >= 2 {
            saw_multi_dash = true;
        }
        let align = match (left_colon, right_colon) {
            (true, true) => TableColumnAlign::Center,
            (false, true) => TableColumnAlign::Right,
            _ => TableColumnAlign::Left,
        };
        alignments.push(align);
    }
    if cells.len() == 1 && !saw_multi_dash {
        return None;
    }
    Some(alignments)
}

fn looks_like_table_header_row(line: &str) -> Option<Vec<String>> {
    let trimmed = line.trim();
    if !trimmed.contains('|') {
        return None;
    }
    let cells = split_markdown_table_row(trimmed);
    let has_outer_pipes = trimmed.starts_with('|') && trimmed.ends_with('|');
    if cells.len() >= 2 || (has_outer_pipes && !cells.is_empty()) {
        Some(cells)
    } else {
        None
    }
}

fn normalize_table_cells(mut cells: Vec<String>, col_count: usize) -> Vec<String> {
    if cells.len() < col_count {
        cells.resize(col_count, String::new());
    } else if cells.len() > col_count {
        let tail = cells.split_off(col_count);
        if let Some(last) = cells.last_mut() {
            for extra in tail {
                if !extra.is_empty() {
                    if !last.is_empty() {
                        last.push_str(" | ");
                    }
                    last.push_str(&extra);
                }
            }
        }
    }
    cells
}

/// Splits raw assistant Markdown into contiguous text segments and GFM Markdown tables while
/// ignoring pipe syntax inside fenced code blocks (`` ``` ``).
pub fn parse_markdown_blocks(raw: &str) -> Vec<MarkdownBlock> {
    if !raw.contains('|') {
        return vec![MarkdownBlock::Text(raw.to_string())];
    }
    let lines: Vec<&str> = raw.split('\n').collect();
    let mut blocks: Vec<MarkdownBlock> = Vec::new();
    let mut text_lines: Vec<&str> = Vec::new();
    let mut in_code_fence = false;
    let mut saw_table = false;
    let mut i = 0usize;

    let flush_text = |text_lines: &mut Vec<&str>, blocks: &mut Vec<MarkdownBlock>| {
        while text_lines.first().is_some_and(|l| l.trim().is_empty()) {
            text_lines.remove(0);
        }
        while text_lines.last().is_some_and(|l| l.trim().is_empty()) {
            text_lines.pop();
        }
        if !text_lines.is_empty() {
            blocks.push(MarkdownBlock::Text(text_lines.join("\n")));
            text_lines.clear();
        }
    };

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_code_fence = !in_code_fence;
            text_lines.push(line);
            i += 1;
            continue;
        }

        if !in_code_fence && i + 1 < lines.len() {
            if let (Some(header_cells), Some(mut alignments)) = (
                looks_like_table_header_row(line),
                parse_table_separator_row(lines[i + 1]),
            ) {
                let col_count = header_cells.len().max(alignments.len());
                if col_count >= 2 || (header_cells.len() == alignments.len() && col_count >= 1) {
                    flush_text(&mut text_lines, &mut blocks);
                    saw_table = true;
                    let headers = normalize_table_cells(header_cells, col_count);
                    alignments.resize(col_count, TableColumnAlign::Left);

                    let mut rows = Vec::new();
                    let mut j = i + 2;
                    while j < lines.len() {
                        let row_line = lines[j];
                        let row_trimmed = row_line.trim();
                        if row_trimmed.is_empty()
                            || !row_trimmed.contains('|')
                            || row_trimmed.starts_with("```")
                            || parse_table_separator_row(row_trimmed).is_some()
                        {
                            break;
                        }
                        rows.push(normalize_table_cells(
                            split_markdown_table_row(row_line),
                            col_count,
                        ));
                        j += 1;
                    }

                    blocks.push(MarkdownBlock::Table(MarkdownTable {
                        headers,
                        alignments,
                        rows,
                    }));
                    i = j;
                    continue;
                }
            }
        }

        text_lines.push(line);
        i += 1;
    }

    if !saw_table {
        return vec![MarkdownBlock::Text(raw.to_string())];
    }
    flush_text(&mut text_lines, &mut blocks);
    blocks
}

/// Computes normalized column width weights summing to `1.0` based on visible header and cell text
/// lengths so compact columns (`Case ID`, `Priority`) stay snug while narrative columns get room.
pub fn markdown_table_column_weights(table: &MarkdownTable) -> Vec<f32> {
    let cols = table.headers.len();
    if cols == 0 {
        return Vec::new();
    }
    let mut raw_weights = vec![6.0_f32; cols];
    for (idx, h) in table.headers.iter().enumerate() {
        let len = parse_inline_markdown(h).display_text.chars().count() as f32;
        raw_weights[idx] = raw_weights[idx].max(len.clamp(6.0, 28.0));
    }
    for row in &table.rows {
        for (idx, cell) in row.iter().take(cols).enumerate() {
            let len = parse_inline_markdown(cell).display_text.chars().count() as f32;
            raw_weights[idx] = raw_weights[idx].max(len.clamp(6.0, 34.0));
        }
    }
    let total: f32 = raw_weights.iter().sum::<f32>().max(1.0);
    raw_weights.into_iter().map(|w| w / total).collect()
}

/// Formats a parsed [`MarkdownTable`] into clean tab-separated plain text for copy/selection.
pub fn markdown_table_plain_text(table: &MarkdownTable) -> String {
    let mut out_lines = Vec::with_capacity(table.rows.len() + 1);
    let header_line = table
        .headers
        .iter()
        .map(|c| parse_inline_markdown(c).display_text)
        .collect::<Vec<_>>()
        .join("\t");
    out_lines.push(header_line);
    for row in &table.rows {
        let line = row
            .iter()
            .map(|c| parse_inline_markdown(c).display_text)
            .collect::<Vec<_>>()
            .join("\t");
        out_lines.push(line);
    }
    out_lines.join("\n")
}

/// Returns the visible display text rendered for a message (`parse_markdown = true` for Bot turns).
pub fn message_display_text(raw: &str, parse_markdown: bool) -> String {
    if !parse_markdown {
        return raw.to_string();
    }
    let blocks = parse_markdown_blocks(raw);
    if blocks.len() == 1 {
        if let MarkdownBlock::Text(text) = &blocks[0] {
            return parse_inline_markdown(text).display_text;
        }
    }
    blocks
        .into_iter()
        .map(|block| match block {
            MarkdownBlock::Text(text) => parse_inline_markdown(&text).display_text,
            MarkdownBlock::Table(table) => markdown_table_plain_text(&table),
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Produces the exact sanitized visible text used both for rendering `SelectableMessageText`
/// and for copying selected / full-conversation text, stripping internal `<think>` blocks,
/// `[SPAWN_BOT: ...]` directives, and raw canvas artifact envelopes.
pub fn sanitize_conversation_message_text(
    role: &str,
    raw_content: &str,
    reasoning_content: Option<String>,
) -> String {
    if role == "user" {
        return crate::turns::sanitize_markdown_links(raw_content);
    }
    let (cleaned_body, _) =
        crate::bot_spawner::sanitize_assistant_turn_output(raw_content, reasoning_content);
    let safe_text = crate::turns::sanitize_markdown_links(&cleaned_body);
    let extracted = crate::canvas_artifacts::extract_chat_artifacts(&safe_text);
    message_display_text(&extracted.display_text, true)
}

/// Character position inside a conversation's message list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChatTextPos {
    pub msg_idx: usize,
    pub char_offset: usize,
}

/// Active drag or keyboard text selection across one or more chat messages.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatSelectionState {
    pub conversation_id: String,
    pub anchor: Option<ChatTextPos>,
    pub head: Option<ChatTextPos>,
    pub dragging: bool,
}

impl ChatSelectionState {
    pub fn clear(&mut self) {
        self.anchor = None;
        self.head = None;
        self.dragging = false;
    }

    pub fn start_drag(&mut self, conv_id: &str, pos: ChatTextPos) {
        self.conversation_id = conv_id.to_string();
        self.anchor = Some(pos);
        self.head = Some(pos);
        self.dragging = true;
    }

    pub fn update_drag(&mut self, pos: ChatTextPos) {
        if self.dragging {
            self.head = Some(pos);
        }
    }

    pub fn end_drag(&mut self) {
        self.dragging = false;
        if self.anchor == self.head {
            self.anchor = None;
            self.head = None;
        }
    }

    pub fn select_range(&mut self, conv_id: &str, start: ChatTextPos, end: ChatTextPos) {
        self.conversation_id = conv_id.to_string();
        self.anchor = Some(start);
        self.head = Some(end);
        self.dragging = false;
    }

    /// Returns normalized `(start, end)` with `start < end` when a non-empty selection is active.
    pub fn normalized_range_for(&self, conv_id: &str) -> Option<(ChatTextPos, ChatTextPos)> {
        if self.conversation_id != conv_id {
            return None;
        }
        let a = self.anchor?;
        let b = self.head?;
        if a == b {
            return None;
        }
        if a < b {
            Some((a, b))
        } else {
            Some((b, a))
        }
    }

    pub fn has_selection_for(&self, conv_id: &str) -> bool {
        self.normalized_range_for(conv_id).is_some()
    }

    /// Returns `(start_char, end_char)` selected inside `msg_idx`, clamped to `msg_char_len`.
    pub fn char_range_for_message(
        &self,
        conv_id: &str,
        msg_idx: usize,
        msg_char_len: usize,
    ) -> Option<(usize, usize)> {
        let (start, end) = self.normalized_range_for(conv_id)?;
        if msg_idx < start.msg_idx || msg_idx > end.msg_idx || msg_char_len == 0 {
            return None;
        }
        let lo = if msg_idx == start.msg_idx {
            start.char_offset.min(msg_char_len)
        } else {
            0
        };
        let hi = if msg_idx == end.msg_idx {
            end.char_offset.min(msg_char_len)
        } else {
            msg_char_len
        };
        (hi > lo).then_some((lo, hi))
    }
}

/// Converts a character offset into a valid UTF-8 byte offset within `text`.
pub fn char_offset_to_byte_offset(text: &str, char_offset: usize) -> usize {
    if char_offset == 0 {
        return 0;
    }
    text.char_indices()
        .nth(char_offset)
        .map(|(byte_idx, _)| byte_idx)
        .unwrap_or(text.len())
}

/// Converts a UTF-8 byte offset (even if unaligned) into a character offset within `text`.
pub fn byte_offset_to_char_offset(text: &str, byte_offset: usize) -> usize {
    let mut clamped = byte_offset.min(text.len());
    while clamped > 0 && !text.is_char_boundary(clamped) {
        clamped -= 1;
    }
    text[..clamped].chars().count()
}

/// Finds `(start_char, end_char)` of the word surrounding `char_offset` for double-click selection.
pub fn word_char_bounds(text: &str, char_offset: usize) -> (usize, usize) {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return (0, 0);
    }
    let idx = char_offset.min(chars.len().saturating_sub(1));
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    if is_word(chars[idx]) {
        let mut start = idx;
        while start > 0 && is_word(chars[start - 1]) {
            start -= 1;
        }
        let mut end = idx + 1;
        while end < chars.len() && is_word(chars[end]) {
            end += 1;
        }
        (start, end)
    } else if chars[idx].is_whitespace() {
        let mut start = idx;
        while start > 0 && chars[start - 1].is_whitespace() {
            start -= 1;
        }
        let mut end = idx + 1;
        while end < chars.len() && chars[end].is_whitespace() {
            end += 1;
        }
        (start, end)
    } else {
        (idx, idx + 1)
    }
}

/// Extracts exact selected text across one or multiple messages.
///
/// - Single-message selection returns the exact selected substring.
/// - Multi-message selection formats cleanly as `<Speaker>:\n<selected text>` separated by `\n\n`.
pub fn extract_selected_conversation_text(
    messages: &[(String, String)],
    selection: &ChatSelectionState,
    conv_id: &str,
) -> Option<String> {
    let (start, end) = selection.normalized_range_for(conv_id)?;
    if messages.is_empty() || start.msg_idx >= messages.len() {
        return None;
    }
    let last_idx = end.msg_idx.min(messages.len() - 1);

    if start.msg_idx == last_idx {
        let text = &messages[start.msg_idx].1;
        let char_len = text.chars().count();
        let lo = char_offset_to_byte_offset(text, start.char_offset.min(char_len));
        let hi = char_offset_to_byte_offset(text, end.char_offset.min(char_len));
        if hi <= lo {
            return None;
        }
        return Some(text[lo..hi].to_string());
    }

    let mut sections: Vec<String> = Vec::new();
    for (idx, (speaker, text)) in messages
        .iter()
        .enumerate()
        .take(last_idx + 1)
        .skip(start.msg_idx)
    {
        let char_len = text.chars().count();
        let lo_ch = if idx == start.msg_idx {
            start.char_offset.min(char_len)
        } else {
            0
        };
        let hi_ch = if idx == last_idx {
            end.char_offset.min(char_len)
        } else {
            char_len
        };
        let lo = char_offset_to_byte_offset(text, lo_ch);
        let hi = char_offset_to_byte_offset(text, hi_ch);
        if hi > lo {
            sections.push(format!("{speaker}:\n{}", &text[lo..hi]));
        }
    }

    if sections.is_empty() {
        None
    } else {
        Some(sections.join("\n\n"))
    }
}

/// Formats an entire conversation thread cleanly for 1-click `Copy chat`.
pub fn format_full_conversation_text(messages: &[(String, String)]) -> String {
    messages
        .iter()
        .filter(|(_, text)| !text.trim().is_empty())
        .map(|(speaker, text)| format!("{speaker}:\n{text}"))
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Computes a full-conversation selection `(0, 0) .. (last_idx, last_char_len)`.
pub fn select_all_conversation_bounds(
    messages: &[(String, String)],
) -> Option<(ChatTextPos, ChatTextPos)> {
    let first_non_empty = messages.iter().position(|(_, t)| !t.is_empty())?;
    let last_non_empty = messages.iter().rposition(|(_, t)| !t.is_empty())?;
    let end_chars = messages[last_non_empty].1.chars().count();
    Some((
        ChatTextPos {
            msg_idx: first_non_empty,
            char_offset: 0,
        },
        ChatTextPos {
            msg_idx: last_non_empty,
            char_offset: end_chars,
        },
    ))
}

/// Cached GPUI shaped line geometry for one rendered chat message body (or block segment).
#[derive(Clone)]
pub struct MessageTextLayoutEntry {
    pub msg_idx: usize,
    pub char_offset_base: usize,
    pub display_text: String,
    pub lines: Vec<WrappedLine>,
    pub line_height: Pixels,
    pub bounds: Bounds<Pixels>,
}

impl MessageTextLayoutEntry {
    pub fn char_len(&self) -> usize {
        self.display_text.chars().count()
    }

    fn byte_offset_for_window_position(&self, window_position: Point<Pixels>) -> usize {
        let clamped_x = window_position
            .x
            .clamp(self.bounds.left(), self.bounds.right());
        let position = point(clamped_x, window_position.y);
        if position.y < self.bounds.top() {
            return 0;
        }
        let mut line_origin = self.bounds.origin;
        let mut line_start_ix = 0usize;
        for line in &self.lines {
            let line_bottom = line_origin.y + line.size(self.line_height).height;
            if position.y > line_bottom {
                line_origin.y = line_bottom;
                line_start_ix += line.len() + 1;
            } else {
                let local = position - line_origin;
                let ix_within_line = match line.closest_index_for_position(local, self.line_height)
                {
                    Ok(ix) | Err(ix) => ix,
                };
                return (line_start_ix + ix_within_line).min(self.display_text.len());
            }
        }
        self.display_text.len()
    }
}

/// Shared layout registry cleared on each render and populated during `prepaint`.
pub type ChatTextLayoutRegistry = Rc<RefCell<Vec<MessageTextLayoutEntry>>>;

/// Hit-tests a window pointer coordinate against all painted chat message layouts.
///
/// When `allow_nearest_gap` is `true` (active drag), pointer coordinates in vertical gaps
/// or horizontal margins snap cleanly to the nearest message boundary so dragging across
/// multiple messages stays fluid.
pub fn hit_test_chat_text_position(
    entries: &[MessageTextLayoutEntry],
    window_position: Point<Pixels>,
    allow_nearest_gap: bool,
) -> Option<ChatTextPos> {
    if entries.is_empty() {
        return None;
    }

    // 1. Exact containment hit first.
    for entry in entries {
        if entry.bounds.contains(&window_position) {
            let byte_off = entry.byte_offset_for_window_position(window_position);
            return Some(ChatTextPos {
                msg_idx: entry.msg_idx,
                char_offset: entry.char_offset_base
                    + byte_offset_to_char_offset(&entry.display_text, byte_off),
            });
        }
    }

    if !allow_nearest_gap {
        return None;
    }

    // 2. Active drag outside exact bounds: sort by top coordinate and snap smoothly.
    let mut ordered: Vec<&MessageTextLayoutEntry> = entries.iter().collect();
    ordered.sort_by(|a, b| {
        f32::from(a.bounds.top())
            .total_cmp(&f32::from(b.bounds.top()))
            .then_with(|| a.msg_idx.cmp(&b.msg_idx))
            .then_with(|| a.char_offset_base.cmp(&b.char_offset_base))
    });

    if let Some(first) = ordered.first() {
        if window_position.y < first.bounds.top() {
            return Some(ChatTextPos {
                msg_idx: first.msg_idx,
                char_offset: first.char_offset_base,
            });
        }
    }

    for (idx, entry) in ordered.iter().enumerate() {
        // Vertically aligned with this message (cursor is in left/right margin).
        if window_position.y >= entry.bounds.top() && window_position.y <= entry.bounds.bottom() {
            let byte_off = if window_position.x < entry.bounds.left() {
                // Clamp to left edge of that visual line.
                entry.byte_offset_for_window_position(point(entry.bounds.left(), window_position.y))
            } else {
                entry
                    .byte_offset_for_window_position(point(entry.bounds.right(), window_position.y))
            };
            return Some(ChatTextPos {
                msg_idx: entry.msg_idx,
                char_offset: entry.char_offset_base
                    + byte_offset_to_char_offset(&entry.display_text, byte_off),
            });
        }

        // In the vertical gap between `entry` and `next`.
        if let Some(next) = ordered.get(idx + 1) {
            if window_position.y > entry.bounds.bottom() && window_position.y < next.bounds.top() {
                let dist_prev = f32::from(window_position.y - entry.bounds.bottom());
                let dist_next = f32::from(next.bounds.top() - window_position.y);
                return if dist_prev <= dist_next {
                    Some(ChatTextPos {
                        msg_idx: entry.msg_idx,
                        char_offset: entry.char_offset_base + entry.char_len(),
                    })
                } else {
                    Some(ChatTextPos {
                        msg_idx: next.msg_idx,
                        char_offset: next.char_offset_base,
                    })
                };
            }
        }
    }

    ordered.last().map(|last| ChatTextPos {
        msg_idx: last.msg_idx,
        char_offset: last.char_offset_base + last.char_len(),
    })
}

/// Builds GPUI [`TextRun`] slices intersecting Markdown spans with an optional byte selection range.
fn build_styled_runs(
    parsed: &ParsedMarkdownText,
    selection_bytes: Option<Range<usize>>,
    base_font: &Font,
    text_color: Hsla,
    code_color: Hsla,
    code_bg: Hsla,
    selection_bg: Hsla,
) -> Vec<TextRun> {
    let mono_font = gpui_font(ui_mono_font_family());
    let bold_font = base_font.clone().bold();
    let italic_font = base_font.clone().italic();

    let make_run = |len: usize, style: InlineStyle, selected: bool| -> TextRun {
        let (font, color, bg) = match style {
            InlineStyle::Plain => (
                base_font.clone(),
                text_color,
                if selected { Some(selection_bg) } else { None },
            ),
            InlineStyle::Bold => (
                bold_font.clone(),
                text_color,
                if selected { Some(selection_bg) } else { None },
            ),
            InlineStyle::Italic => (
                italic_font.clone(),
                text_color,
                if selected { Some(selection_bg) } else { None },
            ),
            InlineStyle::Code => (
                mono_font.clone(),
                code_color,
                if selected {
                    Some(selection_bg)
                } else {
                    Some(code_bg)
                },
            ),
        };
        TextRun {
            len,
            font,
            color,
            background_color: bg,
            underline: None,
            strikethrough: None,
        }
    };

    if parsed.display_text.is_empty() {
        return Vec::new();
    }

    let mut runs: Vec<TextRun> = Vec::with_capacity(parsed.spans.len() + 2);
    for span in &parsed.spans {
        let r = &span.byte_range;
        if r.start >= r.end {
            continue;
        }
        if let Some(ref sel) = selection_bytes {
            let ov_start = r.start.max(sel.start);
            let ov_end = r.end.min(sel.end);
            if ov_start < ov_end {
                if ov_start > r.start {
                    runs.push(make_run(ov_start - r.start, span.style, false));
                }
                runs.push(make_run(ov_end - ov_start, span.style, true));
                if r.end > ov_end {
                    runs.push(make_run(r.end - ov_end, span.style, false));
                }
                continue;
            }
        }
        runs.push(make_run(r.end - r.start, span.style, false));
    }
    runs
}

pub struct SelectableTextLayout {
    lines: Vec<WrappedLine>,
    line_height: Pixels,
    wrap_width: Option<Pixels>,
    max_line_width: Pixels,
}

/// Resolves the target wrap constraint for `SelectableMessageText::request_layout`.
///
/// - Definite `known_dimensions.width` or `AvailableSpace::Definite(w)` yields `Some(w.max(16px))`.
/// - `AvailableSpace::MinContent` NEVER returns `None` (unwrapped 1400px single line!) so Taffy
///   cannot inflate flex/scroll parents wider than the viewport.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WrapProbeMode {
    MinContent,
    Definite(Pixels),
    MaxContent,
}

pub fn resolve_wrap_probe_mode(
    known_width: Option<Pixels>,
    available_width: AvailableSpace,
) -> WrapProbeMode {
    if let Some(w) = known_width {
        return WrapProbeMode::Definite(w.max(px(16.0)));
    }
    match available_width {
        AvailableSpace::Definite(w) => WrapProbeMode::Definite(w.max(px(16.0))),
        AvailableSpace::MinContent => WrapProbeMode::MinContent,
        AvailableSpace::MaxContent => WrapProbeMode::MaxContent,
    }
}

/// Decides whether `prepaint` must re-shape `SelectableMessageText` to its final `bounds.width`.
///
/// Re-shapes BOTH full-width assistant messages (`!shrink_to_fit`) and shrink-to-fit user bubbles
/// (`shrink_to_fit`) whenever the final painted width is tighter than the measured wrap width or
/// narrower than the longest shaped line (preventing right-edge clipping in narrow split panes).
pub fn should_reshape_for_bounds(
    shrink_to_fit: bool,
    prev_wrap_width: Option<Pixels>,
    max_line_width: Pixels,
    bounds_width: Pixels,
) -> bool {
    if bounds_width <= px(0.0) {
        return false;
    }
    match prev_wrap_width {
        None => !shrink_to_fit || max_line_width > bounds_width + px(0.5),
        Some(prev) => {
            if shrink_to_fit {
                (bounds_width + px(1.0) < prev && max_line_width > bounds_width + px(0.5))
                    || max_line_width > bounds_width + px(0.5)
            } else {
                (f32::from(prev) - f32::from(bounds_width)).abs() > 1.0
                    || max_line_width > bounds_width + px(0.5)
            }
        }
    }
}

/// Combines Taffy's probed `container_width` with an optional explicit `max_wrap_width` cap so
/// shrink-to-fit user bubbles NEVER measure an unwrapped single line on `MaxContent` probes and
/// always commit the exact multi-line height on pass 1 (preserving `py_3` bottom padding).
pub fn effective_wrap_width(
    container_width: Option<Pixels>,
    max_wrap_width: Option<Pixels>,
) -> Option<Pixels> {
    match (container_width, max_wrap_width) {
        (Some(cw), Some(mw)) => Some(cw.min(mw)),
        (Some(cw), None) => Some(cw),
        (None, Some(mw)) => Some(mw),
        (None, None) => None,
    }
}

/// Custom GPUI text element rendering selectable, wrappable chat message text with inline Markdown.
pub struct SelectableMessageText {
    msg_idx: usize,
    char_offset_base: usize,
    parsed: ParsedMarkdownText,
    shrink_to_fit: bool,
    max_wrap_width: Option<Pixels>,
    selection_bytes: Option<Range<usize>>,
    text_color: Hsla,
    code_color: Hsla,
    code_bg: Hsla,
    selection_bg: Hsla,
    layout_registry: ChatTextLayoutRegistry,
}

impl SelectableMessageText {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        msg_idx: usize,
        raw_text: &str,
        parse_markdown: bool,
        shrink_to_fit: bool,
        selection_chars: Option<(usize, usize)>,
        text_color: Hsla,
        code_color: Hsla,
        code_bg: Hsla,
        selection_bg: Hsla,
        layout_registry: ChatTextLayoutRegistry,
    ) -> Self {
        let parsed = if parse_markdown {
            parse_inline_markdown(raw_text)
        } else {
            plain_markdown_text(raw_text)
        };
        let selection_bytes = selection_chars.and_then(|(lo_ch, hi_ch)| {
            let lo = char_offset_to_byte_offset(&parsed.display_text, lo_ch);
            let hi = char_offset_to_byte_offset(&parsed.display_text, hi_ch);
            (hi > lo).then_some(lo..hi)
        });
        Self {
            msg_idx,
            char_offset_base: 0,
            parsed,
            shrink_to_fit,
            max_wrap_width: None,
            selection_bytes,
            text_color,
            code_color,
            code_bg,
            selection_bg,
            layout_registry,
        }
    }

    /// Caps wrap measurement even when Taffy probes with `AvailableSpace::MaxContent`.
    pub fn with_max_wrap_width(mut self, width: Pixels) -> Self {
        self.max_wrap_width = Some(width.max(px(16.0)));
        self
    }

    /// Offsets hit-test character indices when a single message spans multiple text blocks
    /// (for example prose above and below a rendered Markdown table).
    pub fn with_char_offset_base(mut self, base: usize) -> Self {
        self.char_offset_base = base;
        self
    }
}

impl IntoElement for SelectableMessageText {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for SelectableMessageText {
    type RequestLayoutState = Rc<RefCell<Option<SelectableTextLayout>>>;
    type PrepaintState = Option<SelectableTextLayout>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        _cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let text_style = window.text_style();
        let font_size = text_style.font_size.to_pixels(window.rem_size());
        let line_height = text_style
            .line_height
            .to_pixels(font_size.into(), window.rem_size());
        let base_font = text_style.font();

        let mut style = Style::default();
        if !self.shrink_to_fit {
            style.size.width = relative(1.0).into();
        }
        style.min_size.width = px(0.0).into();
        style.max_size.width = relative(1.0).into();

        let display_shared = SharedString::from(self.parsed.display_text.clone());
        let runs = build_styled_runs(
            &self.parsed,
            self.selection_bytes.clone(),
            &base_font,
            self.text_color,
            self.code_color,
            self.code_bg,
            self.selection_bg,
        );
        let shrink_to_fit = self.shrink_to_fit;
        let max_wrap_width = self.max_wrap_width;
        let slot: Rc<RefCell<Option<SelectableTextLayout>>> = Rc::new(RefCell::new(None));
        let slot_for_measure = slot.clone();

        let layout_id = window.request_measured_layout(
            style,
            move |known_dimensions, available_space, window, _cx| {
                let probe = resolve_wrap_probe_mode(known_dimensions.width, available_space.width);

                // Never return an unwrapped 1400px single-line width on MinContent probes:
                // that causes Taffy to inflate flex/scroll ancestors wider than the chat column
                // and clip long assistant paragraphs at the right edge.
                if matches!(probe, WrapProbeMode::MinContent) {
                    if !shrink_to_fit {
                        return size(px(0.0), line_height);
                    }
                    // For shrink-to-fit bubbles, preserve a sensible non-zero minimum so Taffy
                    // never collapses the bubble to a 1-char column while still allowing wrapping.
                    let min_w = px(if display_shared.is_empty() { 0.0 } else { 48.0 });
                    return size(min_w, line_height);
                }

                let container_width = match probe {
                    WrapProbeMode::Definite(w) => Some(w),
                    WrapProbeMode::MaxContent | WrapProbeMode::MinContent => None,
                };
                let effective_width = effective_wrap_width(container_width, max_wrap_width);
                // Subtract 2px safety epsilon from wrap_width so glyph rounding never triggers
                // an extra wrap at paint time that mismatches Taffy's committed height.
                let wrap_width = effective_width.map(|w| (w - px(2.0)).max(px(16.0)));

                let lines = window
                    .text_system()
                    .shape_text(display_shared.clone(), font_size, &runs, wrap_width, None)
                    .map(|small| small.into_vec())
                    .unwrap_or_default();

                let mut total_height = px(0.0);
                let mut max_line_width = px(0.0);
                for line in &lines {
                    let sz = line.size(line_height);
                    total_height += sz.height;
                    if sz.width > max_line_width {
                        max_line_width = sz.width;
                    }
                }
                let measured_height = total_height.ceil().max(line_height);
                let natural_w = if max_line_width > px(0.0) {
                    (max_line_width + px(2.0)).ceil()
                } else {
                    px(0.0)
                };
                let measured_width = if shrink_to_fit {
                    effective_width
                        .map(|cw| natural_w.min(cw.floor().max(px(16.0))))
                        .unwrap_or(natural_w)
                } else {
                    effective_width.unwrap_or(natural_w)
                };

                // Only commit Definite (or first) layouts into the slot so a later MaxContent probe
                // cannot clobber a tighter Definite wrapped layout.
                let mut guard = slot_for_measure.borrow_mut();
                let should_store = match (&*guard, wrap_width) {
                    (None, _) => true,
                    (Some(_), Some(_)) => true,
                    (Some(prev), None) => prev.wrap_width.is_none(),
                };
                if should_store {
                    *guard = Some(SelectableTextLayout {
                        lines,
                        line_height,
                        wrap_width,
                        max_line_width,
                    });
                }

                size(measured_width, measured_height)
            },
        );

        (layout_id, slot)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout_slot: &mut Self::RequestLayoutState,
        window: &mut Window,
        _cx: &mut App,
    ) -> Self::PrepaintState {
        let mut layout = layout_slot
            .borrow_mut()
            .take()
            .unwrap_or(SelectableTextLayout {
                lines: Vec::new(),
                line_height: window.text_style().line_height.to_pixels(
                    window
                        .text_style()
                        .font_size
                        .to_pixels(window.rem_size())
                        .into(),
                    window.rem_size(),
                ),
                wrap_width: None,
                max_line_width: px(0.0),
            });

        // Re-shape strictly to final painted bounds whenever the painted box is narrower than
        // the measured wrap width (for BOTH assistant messages and shrink-to-fit user bubbles).
        if should_reshape_for_bounds(
            self.shrink_to_fit,
            layout.wrap_width,
            layout.max_line_width,
            bounds.size.width,
        ) || (layout.lines.is_empty() && !self.parsed.display_text.is_empty())
        {
            let text_style = window.text_style();
            let font_size = text_style.font_size.to_pixels(window.rem_size());
            let base_font = text_style.font();
            let runs = build_styled_runs(
                &self.parsed,
                self.selection_bytes.clone(),
                &base_font,
                self.text_color,
                self.code_color,
                self.code_bg,
                self.selection_bg,
            );
            let target_wrap = Some((bounds.size.width - px(2.0)).max(px(16.0)));
            if let Ok(lines) = window.text_system().shape_text(
                SharedString::from(self.parsed.display_text.clone()),
                font_size,
                &runs,
                target_wrap,
                None,
            ) {
                let vec = lines.into_vec();
                let mut max_w = px(0.0);
                for line in &vec {
                    let w = line.size(layout.line_height).width;
                    if w > max_w {
                        max_w = w;
                    }
                }
                layout.lines = vec;
                layout.wrap_width = target_wrap;
                layout.max_line_width = max_w;
            }
        }

        self.layout_registry
            .borrow_mut()
            .push(MessageTextLayoutEntry {
                msg_idx: self.msg_idx,
                char_offset_base: self.char_offset_base,
                display_text: self.parsed.display_text.clone(),
                lines: layout.lines.clone(),
                line_height: layout.line_height,
                bounds,
            });

        Some(layout)
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _layout_slot: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(layout) = prepaint.take() else {
            return;
        };

        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            let mut line_origin = bounds.origin;
            for line in &layout.lines {
                let _ = line.paint_background(
                    line_origin,
                    layout.line_height,
                    TextAlign::Left,
                    Some(bounds),
                    window,
                    cx,
                );
                let _ = line.paint(
                    line_origin,
                    layout.line_height,
                    TextAlign::Left,
                    Some(bounds),
                    window,
                    cx,
                );
                line_origin.y += line.size(layout.line_height).height;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_messages() -> Vec<(String, String)> {
        vec![
            (
                "You".into(),
                "Hola, ¿cómo va el deploy de producción? 🚀".into(),
            ),
            (
                "Eigna".into(),
                "Todo verde: API live en api.eigna.ai con latencia de 42 ms.".into(),
            ),
            ("You".into(), "Perfecto, gracias!".into()),
        ]
    }

    #[test]
    fn extract_selected_conversation_text_handles_single_message_and_reverse_drag() {
        let msgs = sample_messages();
        let mut sel = ChatSelectionState::default();

        // Forward single-message selection including Spanish accent & emoji.
        sel.select_range(
            "c1",
            ChatTextPos {
                msg_idx: 0,
                char_offset: 6,
            },
            ChatTextPos {
                msg_idx: 0,
                char_offset: 15,
            },
        );
        assert_eq!(
            extract_selected_conversation_text(&msgs, &sel, "c1").as_deref(),
            Some("¿cómo va ")
        );

        // Reverse drag (head < anchor) yields identical substring.
        sel.select_range(
            "c1",
            ChatTextPos {
                msg_idx: 0,
                char_offset: 15,
            },
            ChatTextPos {
                msg_idx: 0,
                char_offset: 6,
            },
        );
        assert_eq!(
            extract_selected_conversation_text(&msgs, &sel, "c1").as_deref(),
            Some("¿cómo va ")
        );
    }

    #[test]
    fn extract_selected_conversation_text_handles_multi_message_spans_and_select_all() {
        let msgs = sample_messages();
        let mut sel = ChatSelectionState::default();

        // Drag across all 3 messages from '?' of msg 0 to middle of msg 2.
        sel.select_range(
            "c1",
            ChatTextPos {
                msg_idx: 0,
                char_offset: 38,
            },
            ChatTextPos {
                msg_idx: 2,
                char_offset: 8,
            },
        );
        assert_eq!(
            extract_selected_conversation_text(&msgs, &sel, "c1").as_deref(),
            Some(
                "You:\n? 🚀\n\nEigna:\nTodo verde: API live en api.eigna.ai con latencia de 42 ms.\n\nYou:\nPerfecto"
            )
        );

        // Select all spans first char of msg 0 through last char of msg 2.
        let (all_start, all_end) = select_all_conversation_bounds(&msgs).unwrap();
        sel.select_range("c1", all_start, all_end);
        let all_text = extract_selected_conversation_text(&msgs, &sel, "c1").unwrap();
        assert_eq!(all_text, format_full_conversation_text(&msgs));

        // Empty or mismatched conversation returns None.
        assert_eq!(extract_selected_conversation_text(&msgs, &sel, "c2"), None);
        sel.clear();
        assert_eq!(extract_selected_conversation_text(&msgs, &sel, "c1"), None);
    }

    #[test]
    fn word_char_bounds_selects_unicode_and_identifier_words() {
        let text = "Check `pq_vault` en producción!";
        // Offset 8 is inside "pq_vault".
        let (lo, hi) = word_char_bounds(text, 8);
        let slice: String = text.chars().skip(lo).take(hi - lo).collect();
        assert_eq!(slice, "pq_vault");

        // Offset 24 is inside "producción".
        let (lo2, hi2) = word_char_bounds(text, 24);
        let slice2: String = text.chars().skip(lo2).take(hi2 - lo2).collect();
        assert_eq!(slice2, "producción");
    }

    #[test]
    fn inline_markdown_parses_bold_italic_code_and_headings_without_dropping_literals() {
        let raw =
            "### Status\nUse **Eigna Base** with *zero* downtime via `eigna-pq-acp`.\n2 * 3 = 6";
        let parsed = parse_inline_markdown(raw);
        assert_eq!(
            parsed.display_text,
            "Status\nUse Eigna Base with zero downtime via eigna-pq-acp.\n2 * 3 = 6"
        );
        assert!(parsed.spans.iter().any(|s| s.style == InlineStyle::Bold
            && &parsed.display_text[s.byte_range.clone()] == "Status"));
        assert!(parsed.spans.iter().any(|s| s.style == InlineStyle::Bold
            && &parsed.display_text[s.byte_range.clone()] == "Eigna Base"));
        assert!(parsed.spans.iter().any(|s| s.style == InlineStyle::Italic
            && &parsed.display_text[s.byte_range.clone()] == "zero"));
        assert!(parsed.spans.iter().any(|s| s.style == InlineStyle::Code
            && &parsed.display_text[s.byte_range.clone()] == "eigna-pq-acp"));
        // Verify contiguous full coverage.
        let mut cursor = 0usize;
        for span in &parsed.spans {
            assert_eq!(span.byte_range.start, cursor);
            cursor = span.byte_range.end;
        }
        assert_eq!(cursor, parsed.display_text.len());
    }

    #[test]
    fn wrap_probe_never_unwraps_on_min_content_and_reshapes_when_bounds_tighten() {
        assert_eq!(
            resolve_wrap_probe_mode(None, AvailableSpace::MinContent),
            WrapProbeMode::MinContent
        );
        assert_eq!(
            resolve_wrap_probe_mode(None, AvailableSpace::MaxContent),
            WrapProbeMode::MaxContent
        );
        assert_eq!(
            resolve_wrap_probe_mode(None, AvailableSpace::Definite(px(420.0))),
            WrapProbeMode::Definite(px(420.0))
        );
        assert_eq!(
            resolve_wrap_probe_mode(Some(px(360.0)), AvailableSpace::MinContent),
            WrapProbeMode::Definite(px(360.0))
        );

        // Assistant text must reshape whenever final bounds differ from measured wrap width.
        assert!(should_reshape_for_bounds(false, None, px(900.0), px(460.0)));
        assert!(should_reshape_for_bounds(
            false,
            Some(px(620.0)),
            px(610.0),
            px(460.0)
        ));
        assert!(!should_reshape_for_bounds(
            false,
            Some(px(460.0)),
            px(440.0),
            px(460.0)
        ));

        // User shrink-to-fit bubbles MUST also reshape if painted bounds tighten below max_line_width.
        assert!(should_reshape_for_bounds(
            true,
            Some(px(640.0)),
            px(520.0),
            px(410.0)
        ));
        assert!(!should_reshape_for_bounds(
            true,
            Some(px(410.0)),
            px(240.0),
            px(242.0)
        ));
    }

    #[test]
    fn effective_wrap_width_caps_max_content_probes_to_bubble_inner_width() {
        // On maximized screens Taffy probes shrink-to-fit bubbles with MaxContent (`None`).
        // Honoring `max_wrap_width` guarantees exact multi-line height on pass 1!
        assert_eq!(effective_wrap_width(None, Some(px(386.0))), Some(px(386.0)));
        assert_eq!(
            effective_wrap_width(Some(px(640.0)), Some(px(386.0))),
            Some(px(386.0))
        );
        assert_eq!(
            effective_wrap_width(Some(px(280.0)), Some(px(386.0))),
            Some(px(280.0))
        );
        assert_eq!(effective_wrap_width(Some(px(500.0)), None), Some(px(500.0)));
        assert_eq!(effective_wrap_width(None, None), None);
    }

    #[test]
    fn markdown_blocks_parse_recorded_pathology_worklist_table_and_preserve_surrounding_prose() {
        let recorded = "\
### Pathology Triage Summary

| Slide ID | Tissue Class | Probability | QC Status | Pathologist Action |
| :--- | :--- | :---: | :---: | ---: |
| **WSI-2041** | Invasive ductal carcinoma | `94.2%` | Passed | Priority 40x review |
| **WSI-2042** | Benign stroma | `88.7%` | Passed | Standard queue |
| **WSI-2043** | Necrotic focus | `71.4%` | Focal blur | Rescan ROI #2 |

Confirm margin clearance on `WSI-2041` before sign-out.

```text
| raw | pipe | inside fence |
| :--- | :--- | :--- |
| stay | literal | text |
```";

        let blocks = parse_markdown_blocks(recorded);
        assert_eq!(blocks.len(), 3);
        match &blocks[0] {
            MarkdownBlock::Text(t) => assert_eq!(t, "### Pathology Triage Summary"),
            other => panic!("expected intro Text block, got {other:?}"),
        }
        match &blocks[1] {
            MarkdownBlock::Table(table) => {
                assert_eq!(
                    table.headers,
                    vec![
                        "Slide ID",
                        "Tissue Class",
                        "Probability",
                        "QC Status",
                        "Pathologist Action"
                    ]
                );
                assert_eq!(
                    table.alignments,
                    vec![
                        TableColumnAlign::Left,
                        TableColumnAlign::Left,
                        TableColumnAlign::Center,
                        TableColumnAlign::Center,
                        TableColumnAlign::Right
                    ]
                );
                assert_eq!(table.rows.len(), 3);
                assert_eq!(table.rows[0][0], "**WSI-2041**");
                assert_eq!(table.rows[0][2], "`94.2%`");
                assert_eq!(table.rows[2][4], "Rescan ROI #2");

                let weights = markdown_table_column_weights(table);
                assert_eq!(weights.len(), 5);
                let sum: f32 = weights.iter().sum();
                assert!((sum - 1.0).abs() < 1e-4);
                // Tissue Class column gets more space than compact Probability column.
                assert!(weights[1] > weights[2]);
            }
            other => panic!("expected Table block, got {other:?}"),
        }
        match &blocks[2] {
            MarkdownBlock::Text(t) => {
                assert!(t.contains("Confirm margin clearance"));
                assert!(t.contains("| raw | pipe | inside fence |"));
            }
            other => panic!("expected outro Text block, got {other:?}"),
        }

        let flat = message_display_text(recorded, true);
        assert!(flat.contains("Pathology Triage Summary"));
        assert!(flat.contains("WSI-2041\tInvasive ductal carcinoma\t94.2%"));
        assert!(flat.contains("Confirm margin clearance"));
        // The real table's separator row was stripped while the fenced code block stayed literal.
        assert!(!flat.contains("| :--- | :--- | :---: | :---: | ---: |"));
        assert!(flat.contains("| stay | literal | text |"));
    }

    #[test]
    fn sanitize_conversation_message_text_strips_think_and_spawn_bot_tags_for_clipboard() {
        let raw_assistant = "<think>Internal chain of thought that must never copy.</think>\n\
            [SPAWN_BOT: name=\"Researcher\" task=\"Audit logs\"]\n\
            ### Audit Result\n\
            All **PQ envelopes** verified cleanly with `eigna://`.";
        let clean = sanitize_conversation_message_text("assistant", raw_assistant, None);
        assert!(!clean.contains("<think>"));
        assert!(!clean.contains("Internal chain of thought"));
        assert!(!clean.contains("SPAWN_BOT"));
        assert!(clean.contains("Audit Result"));
        assert!(clean.contains("All PQ envelopes verified cleanly with eigna://."));

        let messages = vec![
            (
                "You".to_string(),
                sanitize_conversation_message_text("user", "Run the audit", None),
            ),
            ("Orchestrator Bot".to_string(), clean),
        ];
        let full = format_full_conversation_text(&messages);
        assert!(full.starts_with("You:\nRun the audit\n\nOrchestrator Bot:\n"));
        assert!(!full.contains("<think>"));
        assert!(!full.contains("SPAWN_BOT"));
    }

    #[test]
    fn select_all_copy_and_clear_state_transitions() {
        let messages = vec![
            ("You".to_string(), "First message".to_string()),
            ("Orchestrator Bot".to_string(), "Second message".to_string()),
        ];
        let mut sel = ChatSelectionState::default();
        assert!(!sel.has_selection_for("conv-1"));

        // Select-All highlights the entire active conversation.
        let (start, end) = select_all_conversation_bounds(&messages).expect("bounds");
        sel.select_range("conv-1", start, end);
        assert!(sel.has_selection_for("conv-1"));
        assert_eq!(sel.char_range_for_message("conv-1", 0, 13), Some((0, 13)));
        assert_eq!(sel.char_range_for_message("conv-1", 1, 14), Some((0, 14)));

        // Copy extracts the full formatted conversation.
        let copied = extract_selected_conversation_text(&messages, &sel, "conv-1").expect("copied");
        assert_eq!(
            copied,
            "You:\nFirst message\n\nOrchestrator Bot:\nSecond message"
        );

        // Escape / clicking outside clears the selection cleanly.
        sel.clear();
        assert!(!sel.has_selection_for("conv-1"));
        assert_eq!(sel.char_range_for_message("conv-1", 0, 13), None);
        assert_eq!(
            extract_selected_conversation_text(&messages, &sel, "conv-1"),
            None
        );
    }

    #[test]
    fn chat_selection_key_bindings_register_ctrl_a_and_ctrl_c_on_all_platforms_plus_cmd_on_macos() {
        let mac_specs = chat_selection_shortcut_specs_for_os(true);
        assert!(mac_specs.contains(&("ctrl-a", "SelectAllConversation")));
        assert!(mac_specs.contains(&("cmd-a", "SelectAllConversation")));
        assert!(mac_specs.contains(&("ctrl-c", "CopyConversationSelection")));
        assert!(mac_specs.contains(&("cmd-c", "CopyConversationSelection")));
        assert!(mac_specs.contains(&("escape", "ClearConversationSelection")));

        let non_mac_specs = chat_selection_shortcut_specs_for_os(false);
        assert!(non_mac_specs.contains(&("ctrl-a", "SelectAllConversation")));
        assert!(non_mac_specs.contains(&("ctrl-c", "CopyConversationSelection")));
        assert!(non_mac_specs.contains(&("escape", "ClearConversationSelection")));
        assert!(!non_mac_specs.iter().any(|(k, _)| k.starts_with("cmd-")));

        // Verify actual GPUI KeyBinding construction succeeds without panicking.
        let bindings = chat_selection_key_bindings();
        #[cfg(target_os = "macos")]
        assert_eq!(bindings.len(), 5);
        #[cfg(not(target_os = "macos"))]
        assert_eq!(bindings.len(), 3);
    }

    #[test]
    fn conversation_select_all_and_copy_decision_gates_handle_empty_and_non_empty_composer() {
        // Empty focused composer (or unfocused window) allows Cmd+A / Ctrl+A to select full chat.
        assert!(should_select_all_conversation(true, true, false, false));
        // Non-empty focused composer lets TextInput select its own draft text instead.
        assert!(!should_select_all_conversation(true, true, false, true));
        // Locked workspace, non-chat route, or blocking modal never selects chat.
        assert!(!should_select_all_conversation(false, true, false, false));
        assert!(!should_select_all_conversation(true, false, false, false));
        assert!(!should_select_all_conversation(true, true, true, false));

        // Partial drag or full-chat selection copies when no text input has an active selection.
        assert!(should_copy_conversation_selection(
            true, true, false, false, true
        ));
        // Active text-input selection takes precedence over chat copy.
        assert!(!should_copy_conversation_selection(
            true, true, false, true, true
        ));
        // Nothing selected in conversation -> no-op.
        assert!(!should_copy_conversation_selection(
            true, true, false, false, false
        ));
        // Blocking modal or non-chat route -> no-op.
        assert!(!should_copy_conversation_selection(
            true, true, true, false, true
        ));
        assert!(!should_copy_conversation_selection(
            true, false, false, false, true
        ));
    }
}
