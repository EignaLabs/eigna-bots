use crate::clipboard_media::{read_clipboard_asset, ClipboardAssetPayload, ClipboardImagePayload};
use crate::theme::{EignaBotsTheme, ThemeMode};
use gpui::{
    div, fill, point, prelude::*, px, relative, rgba, size, App, AvailableSpace, Bounds,
    ClipboardItem, ContentMask, Context, Element, ElementId, EventEmitter, FocusHandle, Focusable,
    GlobalElementId, Hsla, InspectorElementId, IntoElement, KeyDownEvent, LayoutId, MouseButton,
    MouseDownEvent, Pixels, Point, Render, ScrollHandle, SharedString, Style, TextAlign, TextRun,
    Window, WrappedLine,
};
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextInputEvent {
    Changed(String),
    Submit(String),
    ImagePasted(ClipboardImagePayload),
    FilesPasted(Vec<std::path::PathBuf>),
    HistoryUp,
    HistoryDown,
    Blur,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextKeyOutcome {
    Changed,
    Submitted(String),
    HistoryUp,
    HistoryDown,
    Blurred,
    Copy(String),
    RequestPaste,
    Ignored,
}

/// Pure, window-independent text buffer & cursor state for [`TextInput`].
#[derive(Debug, Clone)]
pub struct TextInputState {
    pub text: String,
    pub cursor: usize,
    pub selected_all: bool,
    pub placeholder: String,
    pub masked: bool,
    pub multiline: bool,
}

impl TextInputState {
    pub fn new(placeholder: impl Into<String>) -> Self {
        Self {
            text: String::new(),
            cursor: 0,
            selected_all: false,
            placeholder: placeholder.into(),
            masked: false,
            multiline: false,
        }
    }

    pub fn with_text(mut self, value: impl Into<String>) -> Self {
        self.set_text(value.into());
        self
    }

    pub fn masked(mut self, masked: bool) -> Self {
        self.masked = masked;
        self
    }

    pub fn multiline(mut self, multiline: bool) -> Self {
        self.multiline = multiline;
        self
    }

    pub fn set_text(&mut self, value: String) {
        self.text = if self.multiline {
            value.replace("\r\n", "\n")
        } else {
            value.replace(['\r', '\n'], " ")
        };
        self.cursor = self.text.len();
        self.selected_all = false;
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.cursor = 0;
        self.selected_all = false;
    }

    pub fn insert_str(&mut self, raw: &str) {
        let sanitized = if self.multiline {
            raw.replace("\r\n", "\n").replace('\r', "\n")
        } else {
            raw.replace(['\r', '\n'], " ")
        };
        if sanitized.is_empty() {
            return;
        }
        if self.selected_all {
            self.text.clear();
            self.cursor = 0;
            self.selected_all = false;
        }
        let pos = self.clamped_cursor();
        self.text.insert_str(pos, &sanitized);
        self.cursor = pos + sanitized.len();
    }

    pub fn backspace(&mut self, word: bool, to_start: bool) -> bool {
        if self.selected_all {
            if self.text.is_empty() {
                self.selected_all = false;
                return false;
            }
            self.clear();
            return true;
        }
        let pos = self.clamped_cursor();
        if pos == 0 {
            return false;
        }
        let target = if to_start {
            0
        } else if word {
            self.prev_word_boundary(pos)
        } else {
            self.prev_char_boundary(pos)
        };
        self.text.drain(target..pos);
        self.cursor = target;
        true
    }

    pub fn delete_forward(&mut self) -> bool {
        if self.selected_all {
            if self.text.is_empty() {
                self.selected_all = false;
                return false;
            }
            self.clear();
            return true;
        }
        let pos = self.clamped_cursor();
        if pos >= self.text.len() {
            return false;
        }
        let next = self.next_char_boundary(pos);
        self.text.drain(pos..next);
        true
    }

    pub fn move_left(&mut self, to_start: bool) {
        self.selected_all = false;
        if to_start {
            self.cursor = 0;
        } else {
            let pos = self.clamped_cursor();
            self.cursor = self.prev_char_boundary(pos);
        }
    }

    pub fn move_right(&mut self, to_end: bool) {
        self.selected_all = false;
        if to_end {
            self.cursor = self.text.len();
        } else {
            let pos = self.clamped_cursor();
            self.cursor = self.next_char_boundary(pos);
        }
    }

    pub fn select_all(&mut self) {
        if !self.text.is_empty() {
            self.selected_all = true;
            self.cursor = self.text.len();
        }
    }

    /// Returns text for rendering, masking characters with `•` when `masked` is true.
    pub fn display_parts(&self) -> (String, String) {
        let pos = self.clamped_cursor();
        let before = &self.text[..pos];
        let after = &self.text[pos..];
        if self.masked {
            (
                "•".repeat(before.chars().count()),
                "•".repeat(after.chars().count()),
            )
        } else {
            (before.to_string(), after.to_string())
        }
    }

    /// Returns `(display_text, display_cursor_byte_offset)` with masking applied when needed.
    pub fn display_text_and_cursor(&self) -> (String, usize) {
        let (before, after) = self.display_parts();
        let cursor_byte = before.len();
        let mut full = String::with_capacity(before.len() + after.len());
        full.push_str(&before);
        full.push_str(&after);
        (full, cursor_byte)
    }

    /// Maps a byte offset from the rendered display text back to a valid UTF-8 offset in `self.text`.
    pub fn set_cursor_from_display_byte(&mut self, display_byte: usize) {
        self.selected_all = false;
        if self.masked {
            let bullet_len = '•'.len_utf8();
            let char_idx = display_byte / bullet_len;
            self.cursor = self
                .text
                .char_indices()
                .nth(char_idx)
                .map(|(idx, _)| idx)
                .unwrap_or(self.text.len());
        } else {
            let mut idx = display_byte.min(self.text.len());
            while idx > 0 && !self.text.is_char_boundary(idx) {
                idx -= 1;
            }
            self.cursor = idx;
        }
    }

    /// Pure keystroke handler so all keyboard editing behavior can be unit tested directly.
    pub fn handle_key_input(
        &mut self,
        key: &str,
        key_char: Option<&str>,
        platform: bool,
        ctrl: bool,
        alt: bool,
        shift: bool,
    ) -> TextKeyOutcome {
        let cmd = platform || ctrl;
        let lower_key = key.to_ascii_lowercase();

        if cmd {
            match lower_key.as_str() {
                "a" => {
                    if self.text.is_empty() {
                        return TextKeyOutcome::Ignored;
                    }
                    self.select_all();
                    return TextKeyOutcome::Changed;
                }
                "v" => return TextKeyOutcome::RequestPaste,
                "c" => {
                    if !self.masked && !self.text.is_empty() {
                        return TextKeyOutcome::Copy(self.text.clone());
                    }
                    return TextKeyOutcome::Ignored;
                }
                "x" => {
                    if self.text.is_empty() {
                        return TextKeyOutcome::Ignored;
                    }
                    let copied = if self.masked {
                        String::new()
                    } else {
                        self.text.clone()
                    };
                    self.clear();
                    return if copied.is_empty() {
                        TextKeyOutcome::Changed
                    } else {
                        TextKeyOutcome::Copy(copied)
                    };
                }
                "backspace" => {
                    return if self.backspace(false, true) {
                        TextKeyOutcome::Changed
                    } else {
                        TextKeyOutcome::Ignored
                    };
                }
                "left" => {
                    self.move_left(true);
                    return TextKeyOutcome::Changed;
                }
                "right" => {
                    self.move_right(true);
                    return TextKeyOutcome::Changed;
                }
                _ => return TextKeyOutcome::Ignored,
            }
        }

        match lower_key.as_str() {
            "escape" => {
                self.selected_all = false;
                TextKeyOutcome::Blurred
            }
            "enter" | "return" => {
                if self.multiline && shift {
                    self.insert_str("\n");
                    TextKeyOutcome::Changed
                } else {
                    TextKeyOutcome::Submitted(self.text.clone())
                }
            }
            "backspace" => {
                if self.backspace(alt, false) {
                    TextKeyOutcome::Changed
                } else {
                    TextKeyOutcome::Ignored
                }
            }
            "delete" => {
                if self.delete_forward() {
                    TextKeyOutcome::Changed
                } else {
                    TextKeyOutcome::Ignored
                }
            }
            "left" => {
                self.move_left(false);
                TextKeyOutcome::Changed
            }
            "right" => {
                self.move_right(false);
                TextKeyOutcome::Changed
            }
            "home" => {
                self.move_left(true);
                TextKeyOutcome::Changed
            }
            "end" => {
                self.move_right(true);
                TextKeyOutcome::Changed
            }
            "up" if !self.multiline => TextKeyOutcome::HistoryUp,
            "down" if !self.multiline => TextKeyOutcome::HistoryDown,
            "tab" => TextKeyOutcome::Ignored,
            _ => {
                if let Some(ch) = key_char {
                    let printable: String = ch.chars().filter(|c| !c.is_control()).collect();
                    if !printable.is_empty() {
                        self.insert_str(&printable);
                        return TextKeyOutcome::Changed;
                    }
                }
                TextKeyOutcome::Ignored
            }
        }
    }

    fn clamped_cursor(&self) -> usize {
        let mut idx = self.cursor.min(self.text.len());
        while idx > 0 && !self.text.is_char_boundary(idx) {
            idx -= 1;
        }
        idx
    }

    fn prev_char_boundary(&self, pos: usize) -> usize {
        if pos == 0 {
            return 0;
        }
        self.text[..pos]
            .char_indices()
            .next_back()
            .map(|(i, _)| i)
            .unwrap_or(0)
    }

    fn next_char_boundary(&self, pos: usize) -> usize {
        if pos >= self.text.len() {
            return self.text.len();
        }
        self.text[pos..]
            .chars()
            .next()
            .map(|c| pos + c.len_utf8())
            .unwrap_or(self.text.len())
    }

    fn prev_word_boundary(&self, pos: usize) -> usize {
        let slice = &self.text[..pos];
        let trimmed = slice.trim_end_matches(|c: char| c.is_whitespace());
        if trimmed.is_empty() {
            return 0;
        }
        trimmed
            .char_indices()
            .rev()
            .find(|(_, c)| c.is_whitespace())
            .map(|(i, c)| i + c.len_utf8())
            .unwrap_or(0)
    }
}

/// Computes horizontal scroll offset for single-line inputs so the caret stays inside `visible_width`.
pub fn single_line_scroll_offset(cursor_x: f32, visible_width: f32) -> f32 {
    let usable = (visible_width - 3.0).max(1.0);
    if cursor_x > usable {
        cursor_x - usable
    } else {
        0.0
    }
}

/// Clamps caret X inside `[left, right - caret_width]` so it never paints past the input border.
pub fn clamp_caret_x(raw_x: f32, left: f32, right: f32, caret_width: f32) -> f32 {
    let max_x = (right - caret_width).max(left);
    raw_x.clamp(left, max_x)
}

#[derive(Clone)]
struct InputTextLayout {
    lines: Vec<WrappedLine>,
    line_height: Pixels,
    wrap_width: Option<Pixels>,
    bounds: Option<Bounds<Pixels>>,
    scroll_x: Pixels,
    is_placeholder: bool,
}

impl InputTextLayout {
    fn position_for_index(&self, index: usize) -> Point<Pixels> {
        let mut line_origin = point(px(0.0), px(0.0));
        let mut line_start_ix = 0usize;

        for line in &self.lines {
            let line_end_ix = line_start_ix + line.len();
            if index < line_start_ix {
                break;
            } else if index > line_end_ix {
                line_origin.y += line.size(self.line_height).height;
                line_start_ix = line_end_ix + 1;
                continue;
            } else {
                let ix_within_line = index - line_start_ix;
                if let Some(pos) = line.position_for_index(ix_within_line, self.line_height) {
                    return line_origin + pos;
                }
                return line_origin;
            }
        }

        line_origin
    }

    fn index_for_position(&self, window_position: Point<Pixels>) -> Option<usize> {
        if self.is_placeholder {
            return Some(0);
        }
        let bounds = self.bounds?;
        let position = point(window_position.x + self.scroll_x, window_position.y);
        if position.y < bounds.top() {
            return Some(0);
        }

        let mut line_origin = bounds.origin;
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
                return Some(line_start_ix + ix_within_line);
            }
        }

        Some(line_start_ix.saturating_sub(1))
    }
}

/// Custom GPUI text element that wraps multiline text inside the container bounds, scrolls
/// single-line inputs horizontally, clips strictly to its bounds, and paints an inline caret
/// at the exact shaped glyph coordinate without shifting text or overflowing borders.
struct TextInputBody {
    text: SharedString,
    is_placeholder: bool,
    multiline: bool,
    is_focused: bool,
    selected_all: bool,
    cursor_byte: usize,
    text_color: Hsla,
    caret_color: Hsla,
    selection_bg: Hsla,
    layout_cache: Rc<RefCell<Option<InputTextLayout>>>,
}

struct TextInputBodyPrepaint {
    layout: InputTextLayout,
    caret_origin: Option<Point<Pixels>>,
}

impl IntoElement for TextInputBody {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for TextInputBody {
    type RequestLayoutState = Rc<RefCell<Option<InputTextLayout>>>;
    type PrepaintState = Option<TextInputBodyPrepaint>;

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
        let font = text_style.font();

        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.min_size.width = px(0.0).into();
        style.flex_grow = 1.0;

        let text = self.text.clone();
        let multiline = self.multiline;
        let is_placeholder = self.is_placeholder;
        let text_color = self.text_color;
        let selection_bg = if self.selected_all && !self.is_placeholder {
            Some(self.selection_bg)
        } else {
            None
        };
        let slot: Rc<RefCell<Option<InputTextLayout>>> = Rc::new(RefCell::new(None));
        let slot_for_measure = slot.clone();

        let layout_id = window.request_measured_layout(
            style,
            move |known_dimensions, available_space, window, _cx| {
                let container_width = known_dimensions.width.or(match available_space.width {
                    AvailableSpace::Definite(w) => Some(w),
                    _ => None,
                });
                let wrap_width = if multiline {
                    // Reserve 2px on the right so an end-of-line caret never clips.
                    container_width.map(|w| (w - px(2.0)).max(px(16.0)))
                } else {
                    None
                };

                let run = TextRun {
                    len: text.len(),
                    font: font.clone(),
                    color: text_color,
                    background_color: selection_bg,
                    underline: None,
                    strikethrough: None,
                };

                let lines = window
                    .text_system()
                    .shape_text(text.clone(), font_size, &[run], wrap_width, None)
                    .map(|small| small.into_vec())
                    .unwrap_or_default();

                let mut total_height = px(0.0);
                for line in &lines {
                    total_height += line.size(line_height).height;
                }
                let measured_height = if multiline {
                    total_height.max(line_height)
                } else {
                    line_height
                };
                // Report only the available container width so long text never widens parents.
                let measured_width = container_width.unwrap_or(px(0.0));

                *slot_for_measure.borrow_mut() = Some(InputTextLayout {
                    lines,
                    line_height,
                    wrap_width,
                    bounds: None,
                    scroll_x: px(0.0),
                    is_placeholder,
                });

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
        let mut layout = layout_slot.borrow_mut().take()?;

        // Safety belt: if Taffy skipped definite width during measurement, re-shape to exact painted bounds.
        if self.multiline && bounds.size.width > px(0.0) {
            let target_wrap = Some((bounds.size.width - px(2.0)).max(px(16.0)));
            if layout.wrap_width != target_wrap {
                let text_style = window.text_style();
                let font_size = text_style.font_size.to_pixels(window.rem_size());
                let selection_bg = if self.selected_all && !self.is_placeholder {
                    Some(self.selection_bg)
                } else {
                    None
                };
                let run = TextRun {
                    len: self.text.len(),
                    font: text_style.font(),
                    color: self.text_color,
                    background_color: selection_bg,
                    underline: None,
                    strikethrough: None,
                };
                if let Ok(lines) = window.text_system().shape_text(
                    self.text.clone(),
                    font_size,
                    &[run],
                    target_wrap,
                    None,
                ) {
                    layout.lines = lines.into_vec();
                    layout.wrap_width = target_wrap;
                }
            }
        }

        layout.bounds = Some(bounds);

        let local_cursor = if self.is_placeholder {
            point(px(0.0), px(0.0))
        } else {
            layout.position_for_index(self.cursor_byte)
        };

        layout.scroll_x = if self.multiline || self.is_placeholder || !self.is_focused {
            px(0.0)
        } else {
            px(single_line_scroll_offset(
                f32::from(local_cursor.x),
                f32::from(bounds.size.width),
            ))
        };

        let caret_origin = if self.is_focused && !self.selected_all {
            Some(point(
                bounds.left() + local_cursor.x - layout.scroll_x,
                bounds.top() + local_cursor.y,
            ))
        } else {
            None
        };

        *self.layout_cache.borrow_mut() = Some(layout.clone());

        Some(TextInputBodyPrepaint {
            layout,
            caret_origin,
        })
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
        let Some(prepaint) = prepaint.take() else {
            return;
        };
        let layout = prepaint.layout;
        let placeholder_shift = if self.is_placeholder && self.is_focused {
            px(3.0)
        } else {
            px(0.0)
        };

        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            let mut line_origin = point(
                bounds.left() + placeholder_shift - layout.scroll_x,
                bounds.top(),
            );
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

            if let Some(caret_origin) = prepaint.caret_origin {
                let caret_w_f32 = 1.5_f32;
                let caret_h = (layout.line_height - px(4.0)).max(px(14.0));
                let caret_y = caret_origin.y + ((layout.line_height - caret_h) / 2.0).max(px(0.0));
                let caret_x = px(clamp_caret_x(
                    f32::from(caret_origin.x),
                    f32::from(bounds.left()),
                    f32::from(bounds.right()),
                    caret_w_f32,
                ));
                window.paint_quad(fill(
                    Bounds::new(point(caret_x, caret_y), size(px(caret_w_f32), caret_h)),
                    self.caret_color,
                ));
            }
        });
    }
}

/// Reusable GPUI text input entity supporting focus, keyboard editing, clipboard paste/copy,
/// selection, multiline Shift+Enter, word wrapping, click-to-place cursor, and masked secret entry.
pub struct TextInput {
    id: SharedString,
    focus_handle: FocusHandle,
    scroll_handle: ScrollHandle,
    last_layout: Rc<RefCell<Option<InputTextLayout>>>,
    pub state: TextInputState,
    borderless: bool,
    compact: bool,
    min_height_px: f32,
    accepts_image_paste: bool,
}

impl TextInput {
    pub fn new(
        id: impl Into<SharedString>,
        placeholder: impl Into<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            id: id.into(),
            focus_handle: cx.focus_handle(),
            scroll_handle: ScrollHandle::new(),
            last_layout: Rc::new(RefCell::new(None)),
            state: TextInputState::new(placeholder),
            borderless: false,
            compact: false,
            min_height_px: 34.0,
            accepts_image_paste: false,
        }
    }

    pub fn with_initial(mut self, value: impl Into<String>) -> Self {
        self.state.set_text(value.into());
        self
    }

    pub fn masked(mut self, masked: bool) -> Self {
        self.state.masked = masked;
        self
    }

    pub fn multiline(mut self, multiline: bool) -> Self {
        self.state.multiline = multiline;
        self
    }

    pub fn borderless(mut self, borderless: bool) -> Self {
        self.borderless = borderless;
        self
    }

    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    pub fn min_height(mut self, px_val: f32) -> Self {
        self.min_height_px = px_val;
        self
    }

    pub fn accepts_image_paste(mut self, accepts: bool) -> Self {
        self.accepts_image_paste = accepts;
        self
    }

    pub fn text(&self) -> &str {
        &self.state.text
    }

    pub fn set_text(&mut self, value: impl Into<String>, cx: &mut Context<Self>) {
        self.state.set_text(value.into());
        if self.state.multiline {
            self.scroll_handle.scroll_to_bottom();
        }
        cx.notify();
    }

    pub fn set_placeholder(&mut self, placeholder: impl Into<String>, cx: &mut Context<Self>) {
        self.state.placeholder = placeholder.into();
        cx.notify();
    }

    pub fn set_masked(&mut self, masked: bool, cx: &mut Context<Self>) {
        if self.state.masked != masked {
            self.state.masked = masked;
            cx.notify();
        }
    }

    pub fn is_masked(&self) -> bool {
        self.state.masked
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.state.clear();
        cx.emit(TextInputEvent::Changed(String::new()));
        cx.notify();
    }

    pub fn focus(&self, window: &mut Window) {
        self.focus_handle.focus(window);
    }

    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus_handle.is_focused(window)
    }

    pub fn has_non_empty_text(&self) -> bool {
        !self.state.text.is_empty()
    }

    pub fn has_active_selection(&self) -> bool {
        !self.state.masked && !self.state.text.is_empty() && self.state.selected_all
    }

    fn hit_test_display_byte(&self, position: Point<Pixels>) -> Option<usize> {
        self.last_layout
            .borrow()
            .as_ref()
            .and_then(|layout| layout.index_for_position(position))
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        // Let Cmd+K and Cmd+N bubble to the shell for global search / new chat shortcuts.
        if ks.modifiers.platform && matches!(ks.key.as_str(), "k" | "K" | "n" | "N" | "q" | "Q") {
            return;
        }

        let outcome = self.state.handle_key_input(
            &ks.key,
            ks.key_char.as_deref(),
            ks.modifiers.platform,
            ks.modifiers.control,
            ks.modifiers.alt,
            ks.modifiers.shift,
        );

        match outcome {
            TextKeyOutcome::Changed => {
                cx.stop_propagation();
                if self.state.multiline && self.state.cursor == self.state.text.len() {
                    self.scroll_handle.scroll_to_bottom();
                }
                cx.emit(TextInputEvent::Changed(self.state.text.clone()));
                cx.notify();
            }
            TextKeyOutcome::Submitted(val) => {
                cx.stop_propagation();
                cx.emit(TextInputEvent::Submit(val));
                cx.notify();
            }
            TextKeyOutcome::HistoryUp => {
                cx.stop_propagation();
                cx.emit(TextInputEvent::HistoryUp);
                cx.notify();
            }
            TextKeyOutcome::HistoryDown => {
                cx.stop_propagation();
                cx.emit(TextInputEvent::HistoryDown);
                cx.notify();
            }
            TextKeyOutcome::Blurred => {
                cx.stop_propagation();
                window.blur();
                cx.emit(TextInputEvent::Blur);
                cx.notify();
            }
            TextKeyOutcome::Copy(text) => {
                cx.stop_propagation();
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                cx.emit(TextInputEvent::Changed(self.state.text.clone()));
                cx.notify();
            }
            TextKeyOutcome::RequestPaste => {
                cx.stop_propagation();
                let clip = cx.read_from_clipboard();
                if self.accepts_image_paste {
                    if let Some(asset) = read_clipboard_asset(clip.as_ref()) {
                        match asset {
                            ClipboardAssetPayload::Image(payload) => {
                                cx.emit(TextInputEvent::ImagePasted(payload));
                            }
                            ClipboardAssetPayload::Files(paths) => {
                                cx.emit(TextInputEvent::FilesPasted(paths));
                            }
                        }
                        cx.notify();
                        return;
                    }
                }
                if let Some(pasted) = clip.and_then(|item| item.text()) {
                    self.state.insert_str(&pasted);
                    if self.state.multiline && self.state.cursor == self.state.text.len() {
                        self.scroll_handle.scroll_to_bottom();
                    }
                    cx.emit(TextInputEvent::Changed(self.state.text.clone()));
                    cx.notify();
                }
            }
            TextKeyOutcome::Ignored => {}
        }
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<TextInputEvent> for TextInput {}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = cx
            .try_global::<ThemeMode>()
            .copied()
            .unwrap_or(ThemeMode::Light);
        let brand = cx
            .try_global::<crate::theme::ActiveBrandTheme>()
            .and_then(|b| b.0.as_ref());
        let theme = EignaBotsTheme::for_mode_and_brand(mode, brand);
        let is_focused = self.focus_handle.is_focused(window);
        let is_empty = self.state.text.is_empty();
        let (display_text, cursor_byte) = if is_empty {
            (self.state.placeholder.clone(), 0)
        } else {
            self.state.display_text_and_cursor()
        };

        let body = TextInputBody {
            text: SharedString::from(display_text),
            is_placeholder: is_empty,
            multiline: self.state.multiline,
            is_focused,
            selected_all: self.state.selected_all,
            cursor_byte,
            text_color: if is_empty {
                theme.muted.into()
            } else {
                theme.ink.into()
            },
            caret_color: theme.accent.into(),
            selection_bg: rgba(0x3b82f633).into(),
            layout_cache: self.last_layout.clone(),
        };

        let mut container = div()
            .id(self.id.clone())
            .track_focus(&self.focus_handle)
            .w_full()
            .min_w_0()
            .min_h(px(self.min_height_px))
            .cursor_text()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                    this.focus_handle.focus(window);
                    if let Some(display_byte) = this.hit_test_display_byte(ev.position) {
                        this.state.set_cursor_from_display_byte(display_byte);
                    } else {
                        this.state.selected_all = false;
                    }
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(Self::on_key_down));

        if self.state.multiline {
            container = container
                .flex_shrink_0()
                .flex()
                .flex_col()
                .max_h(px(180.0))
                .overflow_hidden()
                .overflow_y_scroll()
                .track_scroll(&self.scroll_handle);
        } else {
            container = container.flex().items_center().overflow_hidden();
        }

        if self.compact {
            container = container.text_size(px(13.0)).line_height(px(19.0));
        } else {
            container = container.text_size(px(14.0)).line_height(px(21.0));
        }

        if !self.borderless {
            container = container
                .px_3()
                .py(px(if self.compact { 6.0 } else { 8.0 }))
                .rounded(px(10.0))
                .bg(theme.raised)
                .border_1()
                .border_color(if is_focused {
                    theme.accent
                } else {
                    theme.line_strong
                });
        }

        container.child(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_typing_cursor_movement_backspace_and_utf8() {
        let mut s = TextInputState::new("Type here");
        assert_eq!(
            s.handle_key_input("h", Some("H"), false, false, false, true),
            TextKeyOutcome::Changed
        );
        s.insert_str("ola 👋");
        assert_eq!(s.text, "Hola 👋");

        // Move left over emoji and insert exclamation mark.
        assert_eq!(
            s.handle_key_input("left", None, false, false, false, false),
            TextKeyOutcome::Changed
        );
        s.insert_str("!");
        assert_eq!(s.text, "Hola !👋");

        // Backspace deletes '!' cleanly.
        assert_eq!(
            s.handle_key_input("backspace", None, false, false, false, false),
            TextKeyOutcome::Changed
        );
        assert_eq!(s.text, "Hola 👋");

        // Cmd+A then typing replaces entire buffer.
        assert_eq!(
            s.handle_key_input("a", Some("a"), true, false, false, false),
            TextKeyOutcome::Changed
        );
        assert!(s.selected_all);
        s.insert_str("Fresh");
        assert_eq!(s.text, "Fresh");
        assert!(!s.selected_all);
    }

    #[test]
    fn handles_enter_shift_enter_escape_clipboard_and_masking() {
        let mut multi = TextInputState::new("Prompt").multiline(true);
        multi.insert_str("Line 1");
        assert_eq!(
            multi.handle_key_input("enter", Some("\n"), false, false, false, true),
            TextKeyOutcome::Changed
        );
        multi.insert_str("Line 2");
        assert_eq!(multi.text, "Line 1\nLine 2");
        assert_eq!(
            multi.handle_key_input("enter", Some("\n"), false, false, false, false),
            TextKeyOutcome::Submitted("Line 1\nLine 2".into())
        );

        assert_eq!(
            multi.handle_key_input("c", Some("c"), true, false, false, false),
            TextKeyOutcome::Copy("Line 1\nLine 2".into())
        );
        assert_eq!(
            multi.handle_key_input("v", Some("v"), true, false, false, false),
            TextKeyOutcome::RequestPaste
        );
        assert_eq!(
            multi.handle_key_input("escape", None, false, false, false, false),
            TextKeyOutcome::Blurred
        );

        // Masked API key never reveals characters in display or Cmd+C.
        let mut secret = TextInputState::new("API key").masked(true);
        secret.insert_str("sk-secret-123");
        let (before, after) = secret.display_parts();
        assert_eq!(before, "•••••••••••••");
        assert!(after.is_empty());
        assert_eq!(
            secret.handle_key_input("c", Some("c"), true, false, false, false),
            TextKeyOutcome::Ignored
        );

        // Option+Backspace over multi-byte Unicode whitespace (NBSP) must stay on a char boundary.
        let mut nbsp = TextInputState::new("Prompt");
        nbsp.insert_str("hola\u{00A0}diseño");
        assert!(nbsp.backspace(true, false));
        assert_eq!(nbsp.text, "hola\u{00A0}");
    }

    #[test]
    fn maps_display_cursor_offsets_for_multiline_utf8_and_masked_inputs() {
        let mut prompt = TextInputState::new("Message...").multiline(true);
        let spanish = "genera un video de 10 segundos de una presentacion creativa en el estudio con iluminacion calida y diseno moderno";
        prompt.insert_str(spanish);
        assert_eq!(
            prompt.display_text_and_cursor(),
            (spanish.to_string(), spanish.len())
        );

        // Moving left over UTF-8 accented word keeps display offset aligned to char boundaries.
        prompt.set_text("año\nniño".to_string());
        prompt.move_left(false); // before 'o'
        prompt.move_left(false); // before 'ñ'
        let (disp, byte_pos) = prompt.display_text_and_cursor();
        assert_eq!(disp, "año\nniño");
        assert_eq!(&disp[..byte_pos], "año\nni");

        // Hit-testing mid-codepoint safely rounds down to a valid UTF-8 boundary.
        prompt.set_cursor_from_display_byte(2); // inside 'ñ' (bytes 1..3)
        assert_eq!(prompt.cursor, 1);

        // Masked input maps 3-byte bullet offsets back to original UTF-8 character byte offsets.
        let mut secret = TextInputState::new("API key").masked(true);
        secret.insert_str("a🔑z");
        let (masked_disp, masked_cursor) = secret.display_text_and_cursor();
        assert_eq!(masked_disp, "•••");
        assert_eq!(masked_cursor, 9);
        secret.set_cursor_from_display_byte(3); // after first bullet ('a')
        assert_eq!(secret.cursor, 1);
        secret.set_cursor_from_display_byte(6); // after second bullet ('🔑')
        assert_eq!(secret.cursor, 1 + '🔑'.len_utf8());
        secret.set_cursor_from_display_byte(999); // clamped to end
        assert_eq!(secret.cursor, secret.text.len());
    }

    #[test]
    fn keeps_single_line_scroll_and_caret_clamped_within_bounds() {
        // Short text needs no horizontal scroll.
        assert_eq!(single_line_scroll_offset(42.0, 240.0), 0.0);
        // Overflowing single-line text scrolls right edge to keep the caret visible.
        assert_eq!(single_line_scroll_offset(300.0, 240.0), 63.0);
        // Very narrow container never produces NaN or negative scroll.
        assert_eq!(single_line_scroll_offset(10.0, 0.0), 9.0);

        // Caret stays strictly inside [left, right - caret_width].
        assert_eq!(clamp_caret_x(10.0, 20.0, 620.0, 1.5), 20.0);
        assert_eq!(clamp_caret_x(150.0, 20.0, 620.0, 1.5), 150.0);
        assert_eq!(clamp_caret_x(635.0, 20.0, 620.0, 1.5), 618.5);
    }

    #[test]
    fn empty_input_bubbles_cmd_a_and_cmd_c_to_shell_while_non_empty_handles_locally() {
        let mut empty = TextInputState::new("Message...").multiline(true);
        assert_eq!(
            empty.handle_key_input("a", Some("a"), true, false, false, false),
            TextKeyOutcome::Ignored
        );
        assert_eq!(
            empty.handle_key_input("a", Some("a"), false, true, false, false),
            TextKeyOutcome::Ignored
        );
        assert!(!empty.selected_all);
        assert_eq!(
            empty.handle_key_input("c", Some("c"), true, false, false, false),
            TextKeyOutcome::Ignored
        );
        assert_eq!(
            empty.handle_key_input("c", Some("c"), false, true, false, false),
            TextKeyOutcome::Ignored
        );

        empty.insert_str("Draft text");
        assert_eq!(
            empty.handle_key_input("a", Some("a"), true, false, false, false),
            TextKeyOutcome::Changed
        );
        assert!(empty.selected_all);
        assert_eq!(
            empty.handle_key_input("c", Some("c"), true, false, false, false),
            TextKeyOutcome::Copy("Draft text".into())
        );
    }
}
