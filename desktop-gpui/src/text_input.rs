use crate::theme::{EignaBotsTheme, ThemeMode};
use gpui::{
    div, prelude::*, px, rgba, ClipboardItem, Context, EventEmitter, FocusHandle, Focusable,
    IntoElement, KeyDownEvent, MouseButton, Render, SharedString, Window,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextInputEvent {
    Changed(String),
    Submit(String),
    Blur,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextKeyOutcome {
    Changed,
    Submitted(String),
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

/// Reusable GPUI text input entity supporting focus, keyboard editing, clipboard paste/copy,
/// selection, multiline Shift+Enter, and masked secret entry.
pub struct TextInput {
    id: SharedString,
    focus_handle: FocusHandle,
    pub state: TextInputState,
    borderless: bool,
    compact: bool,
    min_height_px: f32,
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
            state: TextInputState::new(placeholder),
            borderless: false,
            compact: false,
            min_height_px: 34.0,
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

    pub fn text(&self) -> &str {
        &self.state.text
    }

    pub fn set_text(&mut self, value: impl Into<String>, cx: &mut Context<Self>) {
        self.state.set_text(value.into());
        cx.notify();
    }

    pub fn set_placeholder(&mut self, placeholder: impl Into<String>, cx: &mut Context<Self>) {
        self.state.placeholder = placeholder.into();
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.state.clear();
        cx.emit(TextInputEvent::Changed(String::new()));
        cx.notify();
    }

    pub fn focus(&self, window: &mut Window) {
        self.focus_handle.focus(window);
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
                cx.emit(TextInputEvent::Changed(self.state.text.clone()));
                cx.notify();
            }
            TextKeyOutcome::Submitted(val) => {
                cx.stop_propagation();
                cx.emit(TextInputEvent::Submit(val));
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
                if let Some(pasted) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.state.insert_str(&pasted);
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
        let theme = EignaBotsTheme::for_mode(mode);
        let is_focused = self.focus_handle.is_focused(window);
        let is_empty = self.state.text.is_empty();
        let selected_all = self.state.selected_all;
        let (before, after) = self.state.display_parts();

        let text_el = if is_empty {
            div()
                .flex()
                .items_center()
                .min_w_0()
                .w_full()
                .when(is_focused, |el| {
                    el.child(
                        div()
                            .w(px(1.5))
                            .h(px(16.0))
                            .mr(px(2.0))
                            .flex_shrink_0()
                            .rounded_sm()
                            .bg(theme.accent),
                    )
                })
                .child(
                    div()
                        .text_color(theme.muted)
                        .child(self.state.placeholder.clone()),
                )
                .into_any_element()
        } else if selected_all {
            let full = format!("{before}{after}");
            div()
                .px_1()
                .rounded_sm()
                .bg(rgba(0x3b82f633))
                .text_color(theme.ink)
                .child(full)
                .into_any_element()
        } else if is_focused {
            div()
                .flex()
                .items_center()
                .flex_wrap()
                .min_w_0()
                .w_full()
                .text_color(theme.ink)
                .when(!before.is_empty(), |el| el.child(before))
                .child(
                    div()
                        .w(px(1.5))
                        .h(px(16.0))
                        .flex_shrink_0()
                        .rounded_sm()
                        .bg(theme.accent),
                )
                .when(!after.is_empty(), |el| el.child(after))
                .into_any_element()
        } else {
            let full = format!("{before}{after}");
            div()
                .w_full()
                .min_w_0()
                .text_color(theme.ink)
                .child(full)
                .into_any_element()
        };

        let mut container = div()
            .id(self.id.clone())
            .track_focus(&self.focus_handle)
            .w_full()
            .min_w_0()
            .min_h(px(self.min_height_px))
            .cursor_text()
            .flex()
            .items_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _ev, window, cx| {
                    this.focus_handle.focus(window);
                    this.state.selected_all = false;
                    cx.notify();
                }),
            )
            .on_click(cx.listener(|this, _ev, window, cx| {
                this.focus_handle.focus(window);
                this.state.selected_all = false;
                cx.notify();
            }))
            .on_key_down(cx.listener(Self::on_key_down));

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

        container.child(text_el)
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
}
