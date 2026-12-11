use crate::api::{
    build_reply_quote, BotHandoffEvent, ChatMessage, EignaModelTier, GeneratedMediaAsset,
    GeneratedMediaKind, HandoffKind, HandoffStatus, ReplyQuote, DEFAULT_EIGNA_MODEL_ID,
};
use crate::avatar::{derive_coworker_bot_dna, embedded_image_for, image_for_coworker};
use crate::bot_spawner::SpawnDecision;
use crate::bot_voice::{voice_playback_state_for, VoicePlaybackState};
use crate::chat_selection::{
    format_full_conversation_text, hit_test_chat_text_position, markdown_table_column_weights,
    markdown_table_plain_text, message_display_text, parse_inline_markdown, parse_markdown_blocks,
    sanitize_conversation_message_text, word_char_bounds, ChatTextPos, InlineStyle, MarkdownBlock,
    MarkdownTable, SelectableMessageText, TableColumnAlign,
};
use crate::engines::{
    capabilities_for_model, composer_plus_menu_items, deduplicate_antigravity_models,
    effort_position_in_stops, interpolate_effort_position, normalize_antigravity_base_model,
    supported_efforts_for, supported_speed_tiers_for, AttachmentRoute, ComposerPlusAction,
    EngineKind, MediaGenMode, ModelCapabilities, ReasoningEffort, SetCoworkerEnginePayload,
    SpeedSupport, VideoAspectPreset,
};
use crate::executor::{
    collect_extracted_video_frames, video_frames_dir_for_mp4, video_poster_path_for_mp4,
};
use crate::harness_icons::{render_harness_avatar_badge, render_harness_inline_icon};
use crate::permissions::{open_target, reveal_path_in_file_manager};
use crate::state::{
    ActiveMediaGeneration, AppState, AssetSkeletonKind, BotPanelTab, SettingsTab,
    EIGNA_ACCOUNT_ENGINE_ID, ORCHESTRATOR_BOT_ID, ORCHESTRATOR_BOT_NAME,
};
use crate::theme::{
    harness_effort_palette_for_model, ui_mono_font_family, EignaBotsTheme, HarnessEffortPalette,
    ThemeMode, EIGNA_MARK_ICON_PATH, EIGNA_VOICE_FRAME_PATHS,
};
use crate::turns::{extract_sent_files, sanitize_markdown_links, server_carries_turn, ChannelWork};
use crate::views::approvals::apply_approval_decision;
use crate::views::bot_panel;
use crate::views::shell::EignaBotsShell;
use gpui::{
    canvas, div, ease_out_quint, hsla, img, point, prelude::*, pulsating_between, px, relative,
    rgba, svg, Animation, AnimationExt, AnyElement, Bounds, BoxShadow, ClipboardItem, Context,
    ElementId, FontStyle, FontWeight, HighlightStyle, Hsla, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ObjectFit, PathBuilder, Pixels, Point, Rgba, SharedString,
    StyledText,
};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const CHAT_COLUMN_MAX_WIDTH: f32 = 960.0;
pub const HOME_COLUMN_MAX_WIDTH: f32 = 760.0;
pub const CHAT_USER_BUBBLE_MAX_WIDTH: f32 = 680.0;
pub const CHAT_USER_IMAGE_BUBBLE_MAX_WIDTH: f32 = 420.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenTarget {
    WebUrl(String),
    LocalFile(String),
}

/// Validates a chat attachment/link target before handing it to the OS default opener.
/// Allows clean `https://` / `http://` web URLs and existing local files; rejects unsafe
/// schemes (`javascript:`, `data:`, `vbscript:`, etc.) and control characters.
pub fn validate_openable_attachment_target(raw: &str) -> Result<OpenTarget, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Attachment link is empty.".to_string());
    }
    if trimmed.chars().any(char::is_control) {
        return Err("Blocked attachment link containing invalid control characters.".to_string());
    }

    let lower = trimmed.to_ascii_lowercase();
    if let Some(after_scheme) = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
    {
        if trimmed.chars().any(char::is_whitespace) {
            return Err("Blocked malformed web URL containing whitespace.".to_string());
        }
        let host = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
        if host.is_empty() {
            return Err("Blocked web URL without a host.".to_string());
        }
        return Ok(OpenTarget::WebUrl(trimmed.to_string()));
    }

    if let Some(local_raw) = trimmed
        .strip_prefix("file://")
        .or_else(|| trimmed.strip_prefix("FILE://"))
    {
        let local_path = local_raw.trim();
        if !local_path.is_empty() && std::path::Path::new(local_path).exists() {
            return Ok(OpenTarget::LocalFile(local_path.to_string()));
        }
        return Err(format!("Attachment file not found: {local_path}"));
    }

    if let Some(colon_idx) = lower.find(':') {
        let scheme = &lower[..colon_idx];
        let is_windows_drive = scheme.len() == 1
            && scheme.as_bytes()[0].is_ascii_alphabetic()
            && matches!(trimmed.as_bytes().get(colon_idx + 1), Some(b'\\' | b'/'));
        let looks_like_scheme = !scheme.is_empty()
            && !is_windows_drive
            && scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'));
        if looks_like_scheme {
            return Err(format!("Blocked unsupported link scheme: {scheme}:"));
        }
    }

    if std::path::Path::new(trimmed).exists() {
        return Ok(OpenTarget::LocalFile(trimmed.to_string()));
    }
    Err(format!("Attachment file not found: {trimmed}"))
}

/// Pixel distance from the bottom within which the chat feed is considered "at bottom"
/// for auto-following newly received or streaming messages.
pub const CHAT_AUTO_SCROLL_NEAR_BOTTOM_PX: f32 = 120.0;

/// Returns `true` when GPUI's scroll offset is within `CHAT_AUTO_SCROLL_NEAR_BOTTOM_PX`
/// of the bottom. In GPUI, `offset_y` is `<= 0.0` (`0.0` at top, `-max_offset_y` at bottom).
pub fn is_chat_offset_near_bottom(offset_y: f32, max_offset_y: f32) -> bool {
    if max_offset_y <= 0.0 {
        return true;
    }
    let distance_from_bottom = (max_offset_y + offset_y).max(0.0);
    distance_from_bottom <= CHAT_AUTO_SCROLL_NEAR_BOTTOM_PX
}

/// Tracks when the chat message feed should auto-scroll to the bottom without fighting
/// manual upward scrolling while reading conversation history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatAutoScrollState {
    pub pending_scroll_to_bottom: bool,
    pub last_in_chat_route: bool,
    pub last_conversation_id: Option<String>,
    pub last_message_count: usize,
    pub last_message_content_len: usize,
}

impl Default for ChatAutoScrollState {
    fn default() -> Self {
        Self {
            pending_scroll_to_bottom: true,
            last_in_chat_route: false,
            last_conversation_id: None,
            last_message_count: 0,
            last_message_content_len: 0,
        }
    }
}

impl ChatAutoScrollState {
    pub fn arm(&mut self) {
        self.pending_scroll_to_bottom = true;
    }

    pub fn note_left_chat_route(&mut self) {
        self.last_in_chat_route = false;
    }

    /// Evaluates whether the chat `ScrollHandle` should scroll to bottom on this render frame,
    /// consuming `pending_scroll_to_bottom` once applied so manual upward scrolling is never fought.
    pub fn should_scroll_to_bottom_on_render(
        &mut self,
        conv_id: Option<&str>,
        message_count: usize,
        last_message_content_len: usize,
        is_near_bottom: bool,
    ) -> bool {
        let entered_chat_route = !self.last_in_chat_route;
        let conv_changed = self.last_conversation_id.as_deref() != conv_id;
        let content_grew = !conv_changed
            && (message_count > self.last_message_count
                || (message_count == self.last_message_count
                    && last_message_content_len > self.last_message_content_len));

        self.last_in_chat_route = true;
        self.last_conversation_id = conv_id.map(str::to_string);
        self.last_message_count = message_count;
        self.last_message_content_len = last_message_content_len;

        if self.pending_scroll_to_bottom || entered_chat_route || conv_changed {
            self.pending_scroll_to_bottom = false;
            return true;
        }

        content_grew && is_near_bottom
    }
}

/// Computes the snug outer max-width for a user chat bubble so attached image messages never
/// leave an awkward blank void beside the photo on wide/maximized viewports.
pub fn user_bubble_max_width(image_count: usize, caption_chars: usize) -> f32 {
    if image_count == 0 {
        CHAT_USER_BUBBLE_MAX_WIDTH
    } else if image_count == 1 && caption_chars <= 48 {
        244.0
    } else {
        CHAT_USER_IMAGE_BUBBLE_MAX_WIDTH
    }
}

fn render_markdown_table_cell(raw: &str, is_header: bool, theme: &EignaBotsTheme) -> AnyElement {
    let parsed = parse_inline_markdown(raw);
    if parsed.display_text.is_empty() {
        return div().child(" ").into_any_element();
    }
    let mut highlights = Vec::new();
    for span in &parsed.spans {
        let style = match span.style {
            InlineStyle::Plain => continue,
            InlineStyle::Bold => HighlightStyle {
                font_weight: Some(FontWeight::SEMIBOLD),
                ..Default::default()
            },
            InlineStyle::Italic => HighlightStyle {
                font_style: Some(FontStyle::Italic),
                ..Default::default()
            },
            InlineStyle::Code => HighlightStyle {
                color: Some(theme.info_ink.into()),
                background_color: Some(if is_header {
                    theme.surface_3.into()
                } else {
                    theme.surface_2.into()
                }),
                ..Default::default()
            },
        };
        highlights.push((span.byte_range.clone(), style));
    }
    if highlights.is_empty() {
        div().child(parsed.display_text).into_any_element()
    } else {
        StyledText::new(parsed.display_text)
            .with_highlights(highlights)
            .into_any_element()
    }
}

fn render_markdown_table(
    table: &MarkdownTable,
    msg_id: &str,
    table_idx: usize,
    theme: &EignaBotsTheme,
    selected: bool,
    selection_bg: Hsla,
) -> AnyElement {
    let weights = markdown_table_column_weights(table);
    let col_count = table.headers.len().max(1);
    let wide_table = col_count >= 6;
    let min_wide_px = (col_count as f32 * 140.0).max(760.0);

    let align_cell = |col_idx: usize| -> TableColumnAlign {
        table
            .alignments
            .get(col_idx)
            .copied()
            .unwrap_or(TableColumnAlign::Left)
    };

    let build_row = |cells: &[String], is_header: bool, has_bottom_border: bool| -> AnyElement {
        let mut row = div().w_full().min_w_0().flex().flex_row().bg(if selected {
            selection_bg
        } else if is_header {
            theme.surface_2.into()
        } else {
            theme.surface_1.into()
        });
        if has_bottom_border {
            row = row.border_b_1().border_color(if is_header {
                theme.line
            } else {
                theme.hairline_subtle
            });
        }
        row.children(cells.iter().enumerate().map(|(c_idx, cell)| {
            let weight = weights
                .get(c_idx)
                .copied()
                .unwrap_or(1.0 / col_count as f32);
            let mut cell_div = div()
                .w(relative(weight))
                .min_w_0()
                .px_3()
                .py_2()
                .text_size(if is_header { px(12.0) } else { px(12.5) })
                .line_height(if is_header { px(17.0) } else { px(18.0) })
                .font_weight(if is_header {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if is_header { theme.soft } else { theme.ink });
            if c_idx > 0 {
                cell_div = cell_div.border_l_1().border_color(theme.hairline_subtle);
            }
            cell_div = match align_cell(c_idx) {
                TableColumnAlign::Left => cell_div,
                TableColumnAlign::Center => cell_div.text_center(),
                TableColumnAlign::Right => cell_div.text_right(),
            };
            cell_div.child(render_markdown_table_cell(cell, is_header, theme))
        }))
        .into_any_element()
    };

    let row_count = table.rows.len();
    let table_inner = div()
        .when(wide_table, |el| el.w(px(min_wide_px)))
        .when(!wide_table, |el| el.w_full().min_w_0())
        .flex()
        .flex_col()
        .child(build_row(&table.headers, true, row_count > 0))
        .children(
            table
                .rows
                .iter()
                .enumerate()
                .map(|(r_idx, row)| build_row(row, false, r_idx + 1 < row_count)),
        );

    div()
        .id(SharedString::from(format!("md-table-{msg_id}-{table_idx}")))
        .w_full()
        .min_w_0()
        .rounded(px(10.0))
        .border_1()
        .border_color(theme.hairline_subtle)
        .bg(theme.surface_1)
        .when(wide_table, |el| el.overflow_x_scroll())
        .when(!wide_table, |el| el.overflow_hidden())
        .child(table_inner)
        .into_any_element()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageActionIcon {
    Reply,
    Copy,
    Check,
    Helpful,
    Save,
}

pub(crate) struct ActionIconTooltip {
    pub(crate) label: SharedString,
    pub(crate) theme: EignaBotsTheme,
}

impl gpui::Render for ActionIconTooltip {
    fn render(&mut self, _window: &mut gpui::Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py(px(3.0))
            .rounded_md()
            .bg(self.theme.raised)
            .border_1()
            .border_color(self.theme.line_strong)
            .text_size(px(11.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(self.theme.ink)
            .child(self.label.clone())
    }
}

fn icon_pt(bounds: Bounds<Pixels>, nx: f32, ny: f32) -> Point<Pixels> {
    let w = f32::from(bounds.size.width);
    let h = f32::from(bounds.size.height);
    point(
        bounds.left() + px(nx / 14.0 * w),
        bounds.top() + px(ny / 14.0 * h),
    )
}

fn build_thumbs_up_palm(bounds: Bounds<Pixels>, mut b: PathBuilder) -> PathBuilder {
    b.move_to(icon_pt(bounds, 4.7, 6.2));
    b.line_to(icon_pt(bounds, 6.8, 2.5));
    b.curve_to(icon_pt(bounds, 8.0, 3.1), icon_pt(bounds, 7.8, 2.2));
    b.line_to(icon_pt(bounds, 7.7, 5.5));
    b.line_to(icon_pt(bounds, 10.6, 5.5));
    b.curve_to(icon_pt(bounds, 11.7, 6.6), icon_pt(bounds, 11.8, 5.5));
    b.line_to(icon_pt(bounds, 11.0, 10.4));
    b.curve_to(icon_pt(bounds, 9.8, 11.6), icon_pt(bounds, 10.8, 11.6));
    b.line_to(icon_pt(bounds, 4.7, 11.6));
    b.close();
    b
}

fn build_bookmark_ribbon(bounds: Bounds<Pixels>, mut b: PathBuilder) -> PathBuilder {
    b.move_to(icon_pt(bounds, 4.5, 2.2));
    b.line_to(icon_pt(bounds, 9.5, 2.2));
    b.curve_to(icon_pt(bounds, 10.6, 3.3), icon_pt(bounds, 10.6, 2.2));
    b.line_to(icon_pt(bounds, 10.6, 11.8));
    b.line_to(icon_pt(bounds, 7.0, 9.2));
    b.line_to(icon_pt(bounds, 3.4, 11.8));
    b.line_to(icon_pt(bounds, 3.4, 3.3));
    b.curve_to(icon_pt(bounds, 4.5, 2.2), icon_pt(bounds, 3.4, 2.2));
    b.close();
    b
}

/// Renders a crisp 14x14px minimalist vector icon using GPUI `canvas()` + `PathBuilder`.
fn render_message_action_icon(icon: MessageActionIcon, color: Rgba, filled: bool) -> AnyElement {
    canvas(
        |_bounds, _window, _cx| (),
        move |bounds, _, window, _cx| {
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            if w <= 2.0 || h <= 2.0 {
                return;
            }
            let stroke_w = px(1.35);
            match icon {
                MessageActionIcon::Reply => {
                    let mut head = PathBuilder::stroke(stroke_w);
                    head.move_to(icon_pt(bounds, 5.4, 3.0));
                    head.line_to(icon_pt(bounds, 2.2, 5.8));
                    head.line_to(icon_pt(bounds, 5.4, 8.6));
                    if let Ok(path) = head.build() {
                        window.paint_path(path, color);
                    }
                    let mut stem = PathBuilder::stroke(stroke_w);
                    stem.move_to(icon_pt(bounds, 2.5, 5.8));
                    stem.line_to(icon_pt(bounds, 8.0, 5.8));
                    stem.curve_to(icon_pt(bounds, 11.6, 9.4), icon_pt(bounds, 11.6, 5.8));
                    stem.line_to(icon_pt(bounds, 11.6, 11.0));
                    if let Ok(path) = stem.build() {
                        window.paint_path(path, color);
                    }
                }
                MessageActionIcon::Copy => {
                    let mut front = PathBuilder::stroke(px(1.3));
                    front.move_to(icon_pt(bounds, 6.6, 5.2));
                    front.line_to(icon_pt(bounds, 10.4, 5.2));
                    front.curve_to(icon_pt(bounds, 11.8, 6.6), icon_pt(bounds, 11.8, 5.2));
                    front.line_to(icon_pt(bounds, 11.8, 10.4));
                    front.curve_to(icon_pt(bounds, 10.4, 11.8), icon_pt(bounds, 11.8, 11.8));
                    front.line_to(icon_pt(bounds, 6.6, 11.8));
                    front.curve_to(icon_pt(bounds, 5.2, 10.4), icon_pt(bounds, 5.2, 11.8));
                    front.line_to(icon_pt(bounds, 5.2, 6.6));
                    front.curve_to(icon_pt(bounds, 6.6, 5.2), icon_pt(bounds, 5.2, 5.2));
                    front.close();
                    if let Ok(path) = front.build() {
                        window.paint_path(path, color);
                    }

                    let mut back = PathBuilder::stroke(px(1.3));
                    back.move_to(icon_pt(bounds, 8.8, 4.9));
                    back.line_to(icon_pt(bounds, 8.8, 3.6));
                    back.curve_to(icon_pt(bounds, 7.4, 2.2), icon_pt(bounds, 8.8, 2.2));
                    back.line_to(icon_pt(bounds, 3.6, 2.2));
                    back.curve_to(icon_pt(bounds, 2.2, 3.6), icon_pt(bounds, 2.2, 2.2));
                    back.line_to(icon_pt(bounds, 2.2, 7.4));
                    back.curve_to(icon_pt(bounds, 3.6, 8.8), icon_pt(bounds, 2.2, 8.8));
                    back.line_to(icon_pt(bounds, 4.9, 8.8));
                    if let Ok(path) = back.build() {
                        window.paint_path(path, color);
                    }
                }
                MessageActionIcon::Check => {
                    let mut chk = PathBuilder::stroke(px(1.55));
                    chk.move_to(icon_pt(bounds, 2.6, 7.4));
                    chk.line_to(icon_pt(bounds, 5.7, 10.4));
                    chk.line_to(icon_pt(bounds, 11.4, 3.9));
                    if let Ok(path) = chk.build() {
                        window.paint_path(path, color);
                    }
                }
                MessageActionIcon::Helpful => {
                    if filled {
                        if let Ok(fill_path) =
                            build_thumbs_up_palm(bounds, PathBuilder::fill()).build()
                        {
                            window.paint_path(fill_path, color);
                        }
                    }
                    if let Ok(palm) =
                        build_thumbs_up_palm(bounds, PathBuilder::stroke(px(1.3))).build()
                    {
                        window.paint_path(palm, color);
                    }
                    let mut cuff = PathBuilder::stroke(px(1.3));
                    cuff.move_to(icon_pt(bounds, 4.7, 6.2));
                    cuff.line_to(icon_pt(bounds, 2.8, 6.2));
                    cuff.curve_to(icon_pt(bounds, 2.1, 6.9), icon_pt(bounds, 2.1, 6.2));
                    cuff.line_to(icon_pt(bounds, 2.1, 10.9));
                    cuff.curve_to(icon_pt(bounds, 2.8, 11.6), icon_pt(bounds, 2.1, 11.6));
                    cuff.line_to(icon_pt(bounds, 4.7, 11.6));
                    if let Ok(path) = cuff.build() {
                        window.paint_path(path, color);
                    }
                }
                MessageActionIcon::Save => {
                    if filled {
                        if let Ok(fill_path) =
                            build_bookmark_ribbon(bounds, PathBuilder::fill()).build()
                        {
                            window.paint_path(fill_path, color);
                        }
                    }
                    if let Ok(outline) =
                        build_bookmark_ribbon(bounds, PathBuilder::stroke(px(1.3))).build()
                    {
                        window.paint_path(outline, color);
                    }
                }
            }
        },
    )
    .size(px(14.0))
    .into_any_element()
}

const EFFORT_RAIL_WIDTH: f32 = 310.0; // 336px popover - 24px padding - 2px border
const EFFORT_RAIL_HEIGHT: f32 = 28.0;
const EFFORT_TRACK_HEIGHT: f32 = 6.0;
const EFFORT_THUMB_SIZE: f32 = 16.0;
const EFFORT_DETENT_SIZE: f32 = 6.0;
const EFFORT_ANIM_MS: u64 = 220;

/// Progressive energy profile for the Reasoning Effort Bar across all 7 intensity levels
/// (`None` -> `Low` -> `Medium` -> `High` -> `XHigh` -> `Max` -> `Ultra`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffortAnimProfile {
    pub fill_alpha: f32,
    pub shimmer_period_ms: Option<u64>,
    pub shimmer_alpha: f32,
    pub glow_alpha: f32,
    pub track_height_px: f32,
}

/// Returns progressively more intense fill, shimmer cadence, glow aura, and track thickness
/// as reasoning effort increases (`None` stays completely calm and still).
pub fn effort_animation_profile(effort: ReasoningEffort) -> EffortAnimProfile {
    match effort {
        ReasoningEffort::None => EffortAnimProfile {
            fill_alpha: 0.0,
            shimmer_period_ms: None,
            shimmer_alpha: 0.0,
            glow_alpha: 0.0,
            track_height_px: 6.0,
        },
        ReasoningEffort::Low => EffortAnimProfile {
            fill_alpha: 0.60,
            shimmer_period_ms: Some(2600),
            shimmer_alpha: 0.24,
            glow_alpha: 0.14,
            track_height_px: 6.0,
        },
        ReasoningEffort::Medium => EffortAnimProfile {
            fill_alpha: 0.78,
            shimmer_period_ms: Some(1850),
            shimmer_alpha: 0.38,
            glow_alpha: 0.26,
            track_height_px: 6.5,
        },
        ReasoningEffort::High => EffortAnimProfile {
            fill_alpha: 0.92,
            shimmer_period_ms: Some(1250),
            shimmer_alpha: 0.54,
            glow_alpha: 0.42,
            track_height_px: 7.5,
        },
        ReasoningEffort::XHigh => EffortAnimProfile {
            fill_alpha: 0.96,
            shimmer_period_ms: Some(920),
            shimmer_alpha: 0.66,
            glow_alpha: 0.54,
            track_height_px: 8.0,
        },
        ReasoningEffort::Max => EffortAnimProfile {
            fill_alpha: 1.0,
            shimmer_period_ms: Some(740),
            shimmer_alpha: 0.76,
            glow_alpha: 0.66,
            track_height_px: 8.5,
        },
        ReasoningEffort::Ultra => EffortAnimProfile {
            fill_alpha: 1.0,
            shimmer_period_ms: Some(580),
            shimmer_alpha: 0.86,
            glow_alpha: 0.78,
            track_height_px: 9.0,
        },
    }
}

fn effort_intensity_factor(effort: ReasoningEffort) -> f32 {
    match effort {
        ReasoningEffort::None => 0.0,
        ReasoningEffort::Low => 0.22,
        ReasoningEffort::Medium => 0.44,
        ReasoningEffort::High => 0.66,
        ReasoningEffort::XHigh => 0.80,
        ReasoningEffort::Max => 0.92,
        ReasoningEffort::Ultra => 1.0,
    }
}

/// Computes exact midpoint-bounded hit-zone & label widths for `stop_count` stops inside
/// `rail_width` so every detent dot sits centered in its column and widths sum to `rail_width`.
pub fn effort_stop_zone_widths(stop_count: usize, rail_width: f32, thumb_size: f32) -> Vec<f32> {
    if stop_count == 0 {
        return Vec::new();
    }
    if stop_count == 1 {
        return vec![rail_width];
    }
    let travel = (rail_width - thumb_size).max(0.0);
    let centers: Vec<f32> = (0..stop_count)
        .map(|i| (thumb_size / 2.0) + (i as f32 / (stop_count - 1) as f32) * travel)
        .collect();
    let midpoints: Vec<f32> = centers.windows(2).map(|w| (w[0] + w[1]) / 2.0).collect();
    (0..stop_count)
        .map(|i| {
            let left = if i == 0 { 0.0 } else { midpoints[i - 1] };
            let right = if i == stop_count - 1 {
                rail_width
            } else {
                midpoints[i]
            };
            (right - left).max(0.0)
        })
        .collect()
}

/// Horizontal left offset (px) for the luminous shimmer ribbon inside a filled bar of width `fill_w`:
/// starts completely off the left edge (`-shimmer_w`) at `delta = 0.0` and exits past the right edge
/// (`fill_w + shimmer_w`) at `delta = 1.0`.
pub fn shimmer_offset_px(fill_w: f32, shimmer_w: f32, delta: f32) -> f32 {
    let t = delta.clamp(0.0, 1.0);
    let safe_fill = fill_w.max(0.0);
    let safe_shimmer = shimmer_w.max(0.0);
    -safe_shimmer + (safe_fill + 2.0 * safe_shimmer) * t
}

fn with_alpha(color: Rgba, alpha: f32) -> Rgba {
    Rgba {
        a: alpha.clamp(0.0, 1.0),
        ..color
    }
}

fn blend_rgba(from: Rgba, to: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    Rgba {
        r: from.r + (to.r - from.r) * t,
        g: from.g + (to.g - from.g) * t,
        b: from.b + (to.b - from.b) * t,
        a: from.a + (to.a - from.a) * t,
    }
}

fn rgba_luminance(c: Rgba) -> f32 {
    0.299 * c.r + 0.587 * c.g + 0.114 * c.b
}

/// True for dark-mode obsidian palettes (Cursor / Grok `#1E2026`) that need a crisp silver-white
/// edge highlight on dark surfaces so the black bar & thumb stay unmistakably legible.
fn is_dark_obsidian_palette(palette: &HarnessEffortPalette, mode: ThemeMode) -> bool {
    mode == ThemeMode::Dark && rgba_luminance(palette.primary) < 0.20
}

fn effort_accent_color(palette: &HarnessEffortPalette, mode: ThemeMode) -> Rgba {
    if is_dark_obsidian_palette(palette, mode) {
        palette.highlight
    } else {
        palette.primary
    }
}

fn render_zap_bolts(count: usize, size_px: f32, color: Rgba) -> AnyElement {
    let mut row = div().flex().items_center().flex_shrink_0();
    for idx in 0..count {
        let mut icon = svg()
            .path("icons/zap.svg")
            .size(px(size_px))
            .text_color(color);
        if idx > 0 {
            icon = icon.ml(px(-2.0));
        }
        row = row.child(icon);
    }
    row.into_any_element()
}

fn effort_fill_color(palette: &HarnessEffortPalette, effort: ReasoningEffort, pct: f32) -> Rgba {
    let profile = effort_animation_profile(effort);
    let alpha = if effort == ReasoningEffort::None {
        (pct.clamp(0.0, 1.0) * 0.60).clamp(0.0, 0.60)
    } else {
        profile.fill_alpha
    };
    with_alpha(palette.primary, alpha)
}

fn effort_badge_dot_color(
    theme: &EignaBotsTheme,
    palette: &HarnessEffortPalette,
    effort: ReasoningEffort,
) -> Rgba {
    let accent = effort_accent_color(palette, theme.mode);
    match effort {
        ReasoningEffort::None => theme.ink_faint,
        ReasoningEffort::Low => with_alpha(accent, 0.78),
        ReasoningEffort::Medium => with_alpha(accent, 0.90),
        ReasoningEffort::High
        | ReasoningEffort::XHigh
        | ReasoningEffort::Max
        | ReasoningEffort::Ultra => accent,
    }
}

/// Renders the harness-colored fill bar with progressive shimmer & glow aura, dynamic N-stop
/// detents, and gliding circular thumb at `current_pct`.
fn apply_effort_rail_layers(
    el: gpui::Div,
    current_pct: f32,
    theme: EignaBotsTheme,
    palette: HarnessEffortPalette,
    engine_kind: EngineKind,
    effort: ReasoningEffort,
    stops: &[ReasoningEffort],
) -> gpui::Div {
    let pct = current_pct.clamp(0.0, 1.0);
    let profile = effort_animation_profile(effort);
    let intensity = effort_intensity_factor(effort);
    let track_h = profile.track_height_px;
    let track_top = (EFFORT_RAIL_HEIGHT - track_h) / 2.0;
    let detent_top = (EFFORT_RAIL_HEIGHT - EFFORT_DETENT_SIZE) / 2.0;
    let thumb_top = (EFFORT_RAIL_HEIGHT - EFFORT_THUMB_SIZE) / 2.0;
    let thumb_travel = EFFORT_RAIL_WIDTH - EFFORT_THUMB_SIZE;
    let thumb_left = pct * thumb_travel;
    let fill_width = pct * EFFORT_RAIL_WIDTH;
    let fill_color = effort_fill_color(&palette, effort, pct);
    let obsidian_dark = is_dark_obsidian_palette(&palette, theme.mode);
    let accent = effort_accent_color(&palette, theme.mode);
    let is_energized = effort != ReasoningEffort::None;
    let is_breathing = effort.rank() >= ReasoningEffort::Medium.rank();
    let lit_detent_color = if rgba_luminance(palette.primary) > 0.85 {
        with_alpha(gpui::rgb(0x0d0e10), 0.42)
    } else {
        with_alpha(
            blend_rgba(palette.highlight, gpui::rgb(0xffffff), 0.35),
            if is_energized { 0.88 } else { 0.45 },
        )
    };

    let detents: Vec<AnyElement> = stops
        .iter()
        .copied()
        .map(|stop| {
            let stop_pct = effort_position_in_stops(stop, stops);
            let center_x = (EFFORT_THUMB_SIZE / 2.0) + stop_pct * thumb_travel;
            let detent_left = center_x - (EFFORT_DETENT_SIZE / 2.0);
            let is_passed = pct > 0.001 && stop_pct <= pct + 0.001;
            div()
                .absolute()
                .left(px(detent_left))
                .top(px(detent_top))
                .size(px(EFFORT_DETENT_SIZE))
                .rounded_full()
                .bg(if is_passed {
                    lit_detent_color
                } else {
                    theme.line_strong
                })
                .into_any_element()
        })
        .collect();

    let aura_layer: Option<AnyElement> = if fill_width > 0.5 && profile.glow_alpha > 0.0 {
        if is_breathing {
            profile.shimmer_period_ms.map(|period_ms| {
                let glow_id = ElementId::Name(SharedString::from(format!(
                    "effort-bar-glow-{engine_kind:?}-{}",
                    effort.wire_value()
                )));
                div()
                    .absolute()
                    .left_0()
                    .top(px(track_top))
                    .w(px(fill_width))
                    .h(px(track_h))
                    .rounded_full()
                    .with_animation(
                        glow_id,
                        Animation::new(Duration::from_millis(period_ms))
                            .repeat()
                            .with_easing(pulsating_between(0.58, 1.0)),
                        move |aura, pulse| {
                            let blur = (7.5 + 8.5 * intensity) + (4.0 + 4.5 * intensity) * pulse;
                            let spread = (0.6 + 1.4 * intensity) + (0.6 + 1.2 * intensity) * pulse;
                            let glow_col = with_alpha(palette.glow, profile.glow_alpha * pulse);
                            aura.bg(with_alpha(palette.glow, profile.glow_alpha * 0.24 * pulse))
                                .shadow(vec![BoxShadow {
                                    color: glow_col.into(),
                                    offset: point(px(0.0), px(0.0)),
                                    blur_radius: px(blur),
                                    spread_radius: px(spread),
                                }])
                        },
                    )
                    .into_any_element()
            })
        } else {
            Some(
                div()
                    .absolute()
                    .left_0()
                    .top(px(track_top))
                    .w(px(fill_width))
                    .h(px(track_h))
                    .rounded_full()
                    .shadow(vec![BoxShadow {
                        color: with_alpha(palette.glow, profile.glow_alpha).into(),
                        offset: point(px(0.0), px(0.0)),
                        blur_radius: px(7.0),
                        spread_radius: px(0.8),
                    }])
                    .into_any_element(),
            )
        }
    } else {
        None
    };

    let fill_layer: Option<AnyElement> = if fill_width > 0.5 {
        let mut fill_bar = div()
            .absolute()
            .left_0()
            .top(px(track_top))
            .w(px(fill_width))
            .h(px(track_h))
            .rounded_full()
            .overflow_hidden()
            .bg(fill_color);

        if obsidian_dark {
            fill_bar = fill_bar
                .border_1()
                .border_color(with_alpha(palette.highlight, 0.36));
        }

        if let Some(period_ms) = profile.shimmer_period_ms {
            if fill_width > 4.0 && profile.shimmer_alpha > 0.0 {
                let shimmer_w = (fill_width * 0.42).clamp(34.0, 86.0);
                let shimmer_id = ElementId::Name(SharedString::from(format!(
                    "effort-bar-shimmer-{engine_kind:?}-{}",
                    effort.wire_value()
                )));
                let sheen_core = blend_rgba(palette.highlight, gpui::rgb(0xffffff), 0.45);
                let shimmer_layer = div().relative().size_full().with_animation(
                    shimmer_id,
                    Animation::new(Duration::from_millis(period_ms)).repeat(),
                    move |track, delta| {
                        let x = shimmer_offset_px(fill_width, shimmer_w, delta);
                        track.child(
                            div()
                                .absolute()
                                .left(px(x))
                                .top_0()
                                .w(px(shimmer_w))
                                .h_full()
                                .rounded_full()
                                .bg(with_alpha(palette.highlight, profile.shimmer_alpha * 0.38))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .w(px(shimmer_w * 0.62))
                                        .h_full()
                                        .rounded_full()
                                        .bg(with_alpha(
                                            palette.highlight,
                                            profile.shimmer_alpha * 0.66,
                                        ))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            div()
                                                .w(px(shimmer_w * 0.28))
                                                .h_full()
                                                .rounded_full()
                                                .bg(with_alpha(
                                                    sheen_core,
                                                    profile.shimmer_alpha * 0.92,
                                                )),
                                        ),
                                ),
                        )
                    },
                );
                fill_bar = fill_bar.child(shimmer_layer);
            }
        }

        Some(fill_bar.into_any_element())
    } else {
        None
    };

    let base_thumb_shadow = BoxShadow {
        color: hsla(0.0, 0.0, 0.0, 0.24),
        offset: point(px(0.0), px(1.5)),
        blur_radius: px(4.0),
        spread_radius: px(0.0),
    };

    let thumb_base = div()
        .absolute()
        .left(px(thumb_left))
        .top(px(thumb_top))
        .size(px(EFFORT_THUMB_SIZE))
        .rounded_full()
        .bg(theme.surface_2)
        .border_2()
        .border_color(if is_energized {
            accent
        } else {
            theme.line_strong
        })
        .flex()
        .items_center()
        .justify_center()
        .when(is_energized, |t| {
            t.child(
                div()
                    .size(px(5.0))
                    .rounded_full()
                    .bg(with_alpha(accent, profile.fill_alpha)),
            )
        });

    let thumb_el: AnyElement = if is_breathing {
        if let Some(period_ms) = profile.shimmer_period_ms {
            let thumb_glow_id = ElementId::Name(SharedString::from(format!(
                "effort-thumb-glow-{engine_kind:?}-{}",
                effort.wire_value()
            )));
            thumb_base
                .with_animation(
                    thumb_glow_id,
                    Animation::new(Duration::from_millis(period_ms))
                        .repeat()
                        .with_easing(pulsating_between(0.55, 1.0)),
                    move |thumb, pulse| {
                        let blur = (6.5 + 5.5 * intensity) + (3.0 + 3.5 * intensity) * pulse;
                        let spread = (0.6 + 1.2 * intensity) + (0.6 + 1.1 * intensity) * pulse;
                        thumb.shadow(vec![
                            base_thumb_shadow.clone(),
                            BoxShadow {
                                color: with_alpha(palette.glow, profile.glow_alpha * pulse).into(),
                                offset: point(px(0.0), px(0.0)),
                                blur_radius: px(blur),
                                spread_radius: px(spread),
                            },
                        ])
                    },
                )
                .into_any_element()
        } else {
            thumb_base
                .shadow(vec![base_thumb_shadow])
                .into_any_element()
        }
    } else if is_energized && profile.glow_alpha > 0.0 {
        thumb_base
            .shadow(vec![
                base_thumb_shadow,
                BoxShadow {
                    color: with_alpha(palette.glow, profile.glow_alpha).into(),
                    offset: point(px(0.0), px(0.0)),
                    blur_radius: px(6.5),
                    spread_radius: px(0.8),
                },
            ])
            .into_any_element()
    } else {
        thumb_base
            .shadow(vec![base_thumb_shadow])
            .into_any_element()
    };

    el.when_some(aura_layer, |layer, aura| layer.child(aura))
        .when_some(fill_layer, |layer, fill| layer.child(fill))
        .children(detents)
        .child(thumb_el)
}

/// Condenses a notable routing receipt into a quiet 2-3 word badge for Chat messages.
/// Routine private/local receipts return `None` so chat messages stay uncluttered.
pub fn compact_receipt_label(raw: &str) -> Option<String> {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("blocked") {
        return Some("Blocked · Private".into());
    }
    if lower.contains("redacted") {
        return Some("Shielded · Redacted".into());
    }
    if lower.contains("markets") {
        return Some("Private · Markets".into());
    }
    if lower.contains("cloud microvm") {
        return Some("ACP · Cloud microVM · eigna://".into());
    }
    if raw.starts_with("ACP · eigna://") || lower.contains("eigna-pq-acp") {
        return Some("ACP · eigna://".into());
    }
    if raw.starts_with("ACP · stdio") || lower.contains("acp-stdio") {
        return Some("ACP · stdio".into());
    }
    if lower.contains("eigna-only")
        || lower.contains("0 bytes")
        || lower.contains("private · local")
        || lower.contains("local model")
    {
        return None;
    }
    if let Some((_, tail)) = raw.rsplit_once(" · ") {
        let trimmed = tail.trim();
        if !trimmed.is_empty() && trimmed.len() <= 24 {
            return Some(format!("Shielded · {trimmed}"));
        }
    }
    Some("Shielded".into())
}

fn current_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Select a conversation by ID, clear its unread indicator, align the active Bot,
/// and restore any unacked first message.
pub fn select_conversation(state: &mut AppState, conversation_id: &str) -> bool {
    let Some(conv) = state.conversations.iter().find(|c| c.id == conversation_id) else {
        return false;
    };
    let conv_id = conv.id.clone();
    let cw_id = conv.coworker_id.clone();
    let group_id = conv.group_id.clone();
    state.selected_conversation_id = conv_id.clone();
    state.selected_coworker_id = cw_id;
    state.active_group_id = group_id;
    state.clear_conversation_unread(&conv_id);
    state.clear_media_gen_progress();
    state.stop_inline_video_playback();
    state.composer_notice = None;
    state.pending_reply = None;
    if let Some(cw) = state.coworker_by_id(&state.selected_coworker_id) {
        state.computer.active_coworker = cw.name.clone();
    }
    let caps = state.active_capabilities_for_conversation(&conv_id);
    state.sync_composer_for_capabilities(&caps);

    let delivered = !state.messages_for(conversation_id).is_empty();
    if let Some(restored) =
        state
            .kept_first_messages
            .put_back(conversation_id, delivered, current_epoch_ms())
    {
        state.composer_draft = restored;
    }
    true
}

/// Append a trimmed user message to the active conversation, update title/preview,
/// and enter thinking state.
pub fn append_user_message(state: &mut AppState, raw_content: &str) -> Option<ChatMessage> {
    append_user_message_with_images(state, raw_content, Vec::new())
}

/// Append a user message with optional attached/pasted local image preview paths.
pub fn append_user_message_with_images(
    state: &mut AppState,
    raw_content: &str,
    attached_image_paths: Vec<String>,
) -> Option<ChatMessage> {
    append_user_message_with_reply(state, raw_content, attached_image_paths, None)
}

/// Append a user message with optional attached/pasted image previews and reply quote metadata.
pub fn append_user_message_with_reply(
    state: &mut AppState,
    raw_content: &str,
    attached_image_paths: Vec<String>,
    reply_to: Option<ReplyQuote>,
) -> Option<ChatMessage> {
    let content = raw_content.trim();
    if content.is_empty() && attached_image_paths.is_empty() {
        return None;
    }

    let channel_id = state.selected_conversation_id.clone();
    let agent_id = state.selected_coworker_id.clone();
    let is_first = state.messages_for(&channel_id).is_empty();
    let display_text = if content.is_empty() { "Image" } else { content };
    state.begin_user_turn(&channel_id, display_text, current_epoch_ms());

    let next_num = state.messages_for(&channel_id).len() + 1;
    let message = ChatMessage {
        id: format!("m-{next_num}"),
        role: "user".into(),
        content: content.to_string(),
        timestamp: "Just now".into(),
        engine_label: None,
        routing_receipt: None,
        reasoning_content: None,
        handoffs: Vec::new(),
        sender_bot_id: None,
        generated_media: None,
        attached_image_paths,
        reply_to,
    };

    state.push_message(&channel_id, message.clone());
    state.composer_draft.clear();
    state.set_carried_work(vec![ChannelWork {
        kind: "turn".into(),
        run_id: Some(format!("run-{next_num}")),
        agent_id: Some(agent_id),
        label: Some("Thinking…".into()),
    }]);

    if let Some(conv) = state.conversations.iter_mut().find(|c| c.id == channel_id) {
        if is_first || conv.title == "New conversation" {
            let one_line: String = display_text
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            conv.title = one_line.chars().take(64).collect();
        }
        conv.preview = display_text.chars().take(110).collect();
        conv.updated_at = "Now".into();
    }

    Some(message)
}

/// Compact reply quote block rendered inside both user and bot bubbles when `msg.reply_to` is set.
pub fn render_reply_quote_chip(quote: &ReplyQuote, theme: &EignaBotsTheme) -> AnyElement {
    div()
        .w_full()
        .min_w_0()
        .px_2p5()
        .py_1p5()
        .rounded(px(10.0))
        .bg(theme.sunk)
        .border_1()
        .border_color(theme.hairline_subtle)
        .flex()
        .gap_2()
        .child(
            div()
                .w(px(2.5))
                .min_h(px(28.0))
                .flex_shrink_0()
                .rounded_full()
                .bg(theme.accent),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .w_full()
                        .truncate()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.soft)
                        .child(quote.sender_label.clone()),
                )
                .child(
                    div()
                        .w_full()
                        .truncate()
                        .text_xs()
                        .text_color(theme.muted)
                        .child(quote.preview.clone()),
                ),
        )
        .into_any_element()
}

/// Composer reply preview bar rendered at the top of the Chat composer card when replying to a message.
pub fn render_composer_reply_bar(
    state: &AppState,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> Option<AnyElement> {
    let quote = state.pending_reply.as_ref()?;
    Some(
        div()
            .w_full()
            .min_w_0()
            .flex_shrink_0()
            .px_3()
            .py_2()
            .rounded(px(12.0))
            .bg(theme.surface_1)
            .border_1()
            .border_color(theme.line)
            .flex()
            .items_center()
            .justify_between()
            .gap_2p5()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .gap_2p5()
                    .child(
                        div()
                            .w(px(2.5))
                            .min_h(px(28.0))
                            .flex_shrink_0()
                            .rounded_full()
                            .bg(theme.accent),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .child(
                                div()
                                    .w_full()
                                    .truncate()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.ink)
                                    .child(format!("Replying to {}", quote.sender_label)),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .truncate()
                                    .text_xs()
                                    .text_color(theme.muted)
                                    .child(quote.preview.clone()),
                            ),
                    ),
            )
            .child(
                div()
                    .id("chat-clear-pending-reply")
                    .flex_shrink_0()
                    .size(px(22.0))
                    .rounded_full()
                    .cursor_pointer()
                    .hover(|s| s.bg(theme.sunk).text_color(theme.ink))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.muted)
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.state.clear_pending_reply();
                        cx.notify();
                    }))
                    .child("×"),
            )
            .into_any_element(),
    )
}

/// Shared composer attachment / clipboard asset preview strip rendered at the top of both
/// the Chat and Home composer cards (supports Image thumbnails, Video preview cards,
/// Audio waveform chips, and Document type-badge chips with individual `×` remove buttons).
pub fn render_composer_attachment_preview(
    scope: &str,
    state: &AppState,
    active_media_mode: Option<MediaGenMode>,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> Option<AnyElement> {
    use crate::clipboard_media::{
        asset_badge_label, classify_clipboard_asset_extension, composer_image_display_label,
        format_human_byte_size, ClipboardAssetKind,
    };

    // Build effective list from `staged_attachments`, falling back to legacy single-attachment fields.
    let items: Vec<crate::state::StagedComposerAttachment> = if !state.staged_attachments.is_empty()
    {
        state.staged_attachments.clone()
    } else if state.ref_image_path.is_some()
        || state
            .attached_file_meta
            .as_ref()
            .is_some_and(|meta| meta.is_image)
    {
        let preview_path = state.ref_image_path.clone().or_else(|| {
            state
                .attached_file_meta
                .as_ref()
                .and_then(|meta| meta.path.as_deref())
                .map(std::path::PathBuf::from)
        });
        let raw_name = state
            .ref_image_name
            .as_deref()
            .or_else(|| state.attached_file.as_ref().map(|(n, _)| n.as_str()))
            .unwrap_or("pasted.png")
            .to_string();
        let byte_len = preview_path
            .as_ref()
            .and_then(|p| p.metadata().ok())
            .map(|m| m.len())
            .unwrap_or(0);
        vec![crate::state::StagedComposerAttachment {
            id: "legacy-img".into(),
            filename: raw_name,
            snippet: state
                .attached_file
                .as_ref()
                .map(|(_, s)| s.clone())
                .unwrap_or_default(),
            path: preview_path.map(|p| p.to_string_lossy().to_string()),
            asset_kind: ClipboardAssetKind::Image,
            byte_len,
            duration_label: None,
            route: AttachmentRoute::Direct,
            reference_image_b64: state.ref_image_b64.clone(),
        }]
    } else if let Some((fname, snippet)) = state.attached_file.as_ref() {
        let path = state
            .attached_file_meta
            .as_ref()
            .and_then(|m| m.path.clone());
        let byte_len = path
            .as_deref()
            .and_then(|p| std::fs::metadata(p).ok())
            .map(|m| m.len())
            .unwrap_or(snippet.len() as u64);
        vec![crate::state::StagedComposerAttachment {
            id: "legacy-file".into(),
            filename: fname.clone(),
            snippet: snippet.clone(),
            path,
            asset_kind: classify_clipboard_asset_extension(fname),
            byte_len,
            duration_label: None,
            route: state
                .attached_file_meta
                .as_ref()
                .map(|m| m.route)
                .unwrap_or(AttachmentRoute::Direct),
            reference_image_b64: None,
        }]
    } else {
        return None;
    };

    let role_pill: Option<&'static str> = match active_media_mode {
        Some(MediaGenMode::Video | MediaGenMode::Motion | MediaGenMode::Swap) => Some("Video ref"),
        Some(MediaGenMode::Image) => Some("Ref image"),
        None => None,
    };

    let cards: Vec<AnyElement> = items
        .into_iter()
        .enumerate()
        .map(|(idx, item)| {
            let remove_id = item.id.clone();
            let is_legacy = remove_id.starts_with("legacy-");
            let size_label = (item.byte_len > 0).then(|| format_human_byte_size(item.byte_len));
            let badge_text = asset_badge_label(&item.filename);
            let remove_btn_id = SharedString::from(format!("{scope}-clear-attachment-{idx}"));

            let remove_btn = div()
                .id(remove_btn_id)
                .size(px(20.0))
                .flex_shrink_0()
                .rounded_full()
                .cursor_pointer()
                .bg(theme.surface_2)
                .border_1()
                .border_color(theme.line)
                .hover(|s| s.bg(theme.surface_3).text_color(theme.ink))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.muted)
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    if is_legacy {
                        this.state.clear_attachment();
                    } else {
                        this.state.remove_staged_attachment(&remove_id);
                    }
                    cx.notify();
                }))
                .child("×");

            match item.asset_kind {
                ClipboardAssetKind::Image => {
                    let preview_path = item.path.as_deref().map(std::path::PathBuf::from);
                    let has_preview_file = preview_path
                        .as_ref()
                        .is_some_and(|p| p.metadata().map(|m| m.len() > 0).unwrap_or(false));
                    let display_label = composer_image_display_label(&item.filename);
                    let fallback_icon_color = theme.soft;
                    let meta_line = size_label.unwrap_or_else(|| badge_text.clone());

                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .p(px(6.0))
                        .pr_2()
                        .max_w(px(240.0))
                        .rounded(px(12.0))
                        .bg(theme.sunk)
                        .border_1()
                        .border_color(theme.line_strong)
                        .child(
                            div()
                                .size(px(64.0))
                                .flex_shrink_0()
                                .rounded(px(10.0))
                                .overflow_hidden()
                                .bg(theme.surface_2)
                                .border_1()
                                .border_color(theme.line)
                                .child(if has_preview_file {
                                    img(preview_path.unwrap_or_default())
                                        .size(px(64.0))
                                        .object_fit(ObjectFit::Cover)
                                        .with_fallback(move || {
                                            div()
                                                .size(px(64.0))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .child(
                                                    svg()
                                                        .path("icons/image.svg")
                                                        .size(px(22.0))
                                                        .text_color(fallback_icon_color),
                                                )
                                                .into_any_element()
                                        })
                                        .into_any_element()
                                } else {
                                    div()
                                        .size(px(64.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            svg()
                                                .path("icons/image.svg")
                                                .size(px(22.0))
                                                .text_color(theme.soft),
                                        )
                                        .into_any_element()
                                }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .truncate()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .child(display_label),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .child(
                                            div()
                                                .text_size(px(10.0))
                                                .text_color(theme.muted)
                                                .child(meta_line),
                                        )
                                        .when_some(role_pill, |row, pill| {
                                            row.child(
                                                div()
                                                    .px_1p5()
                                                    .py(px(1.0))
                                                    .rounded_full()
                                                    .bg(theme.info_bg)
                                                    .text_size(px(9.5))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme.info_ink)
                                                    .child(pill),
                                            )
                                        }),
                                ),
                        )
                        .child(remove_btn)
                        .into_any_element()
                }
                ClipboardAssetKind::Video => {
                    let sub_meta = match (item.duration_label.as_deref(), size_label.as_deref()) {
                        (Some(dur), Some(sz)) => format!("{dur} · {sz}"),
                        (Some(dur), None) => dur.to_string(),
                        (None, Some(sz)) => format!("{badge_text} · {sz}"),
                        (None, None) => badge_text.clone(),
                    };
                    let tools_pill = (item.route == AttachmentRoute::ViaTools).then_some("tools");
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .p(px(6.0))
                        .pr_2()
                        .max_w(px(240.0))
                        .rounded(px(12.0))
                        .bg(theme.sunk)
                        .border_1()
                        .border_color(theme.line_strong)
                        .child(
                            div()
                                .size(px(48.0))
                                .flex_shrink_0()
                                .rounded(px(8.0))
                                .bg(gpui::rgb(0x181a1f))
                                .border_1()
                                .border_color(theme.line)
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .size(px(22.0))
                                        .rounded_full()
                                        .bg(gpui::rgba(0xffffff24))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            svg()
                                                .path("icons/play.svg")
                                                .size(px(11.0))
                                                .text_color(gpui::rgb(0xffffff)),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(8.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(gpui::rgba(0xffffffcc))
                                        .child(badge_text.clone()),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .truncate()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .child(item.filename.clone()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .child(
                                            div()
                                                .text_size(px(10.0))
                                                .text_color(theme.muted)
                                                .child(sub_meta),
                                        )
                                        .when_some(tools_pill, |row, pill| {
                                            row.child(
                                                div()
                                                    .px_1p5()
                                                    .py(px(1.0))
                                                    .rounded_full()
                                                    .bg(theme.info_bg)
                                                    .text_size(px(9.5))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme.info_ink)
                                                    .child(pill),
                                            )
                                        }),
                                ),
                        )
                        .child(remove_btn)
                        .into_any_element()
                }
                ClipboardAssetKind::Audio => {
                    let sub_meta = match (item.duration_label.as_deref(), size_label.as_deref()) {
                        (Some(dur), Some(sz)) => format!("{dur} · {sz}"),
                        (Some(dur), None) => dur.to_string(),
                        (None, Some(sz)) => format!("{badge_text} · {sz}"),
                        (None, None) => badge_text.clone(),
                    };
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .p(px(6.0))
                        .pr_2()
                        .max_w(px(236.0))
                        .rounded(px(12.0))
                        .bg(theme.sunk)
                        .border_1()
                        .border_color(theme.line_strong)
                        .child(
                            div()
                                .size(px(40.0))
                                .flex_shrink_0()
                                .rounded(px(8.0))
                                .bg(theme.info_bg)
                                .border_1()
                                .border_color(theme.line)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    svg()
                                        .path("icons/audio-lines.svg")
                                        .size(px(18.0))
                                        .text_color(theme.info_ink),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .truncate()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .child(item.filename.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(theme.muted)
                                        .child(sub_meta),
                                ),
                        )
                        .child(remove_btn)
                        .into_any_element()
                }
                ClipboardAssetKind::Document => {
                    let sub_meta = size_label.unwrap_or_else(|| "Document".into());
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .p(px(6.0))
                        .pr_2()
                        .max_w(px(236.0))
                        .rounded(px(12.0))
                        .bg(theme.sunk)
                        .border_1()
                        .border_color(theme.line_strong)
                        .child(
                            div()
                                .h(px(40.0))
                                .min_w(px(40.0))
                                .px_1p5()
                                .flex_shrink_0()
                                .rounded(px(8.0))
                                .bg(theme.surface_2)
                                .border_1()
                                .border_color(theme.line)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(10.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.accent)
                                .child(badge_text),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .truncate()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .child(item.filename.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(theme.muted)
                                        .child(sub_meta),
                                ),
                        )
                        .child(remove_btn)
                        .into_any_element()
                }
            }
        })
        .collect();

    Some(
        div()
            .w_full()
            .min_w_0()
            .flex_shrink_0()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .children(cards)
            .into_any_element(),
    )
}

/// Stops the currently running turn and clears thinking state.
pub fn stop_active_turn(state: &mut AppState) {
    let agent_id = state.selected_coworker_id.clone();
    let thread_id = state.selected_conversation_id.clone();
    if state.health.ok {
        let _ = state.client.stop_carried_turn(&agent_id, &thread_id);
    }
    state.ack_turn_started(&thread_id);
    state.mark_turn_stopped();
    state.status_banner = Some("Stopped active turn.".into());
}

/// Cycles the active Bot's bound engine between Eigna default and connected accounts.
pub fn cycle_coworker_engine(state: &mut AppState, agent_id: &str) -> String {
    let current_id = state
        .engine_binding_for(agent_id)
        .and_then(|b| b.engine_account_id.clone());

    let mut choices: Vec<Option<String>> = vec![None];
    for acc in &state.engine_accounts {
        choices.push(Some(acc.id.clone()));
    }

    let current_idx = choices.iter().position(|c| *c == current_id).unwrap_or(0);
    let next_account_id = choices[(current_idx + 1) % choices.len()].clone();

    if state.health.ok {
        let payload = SetCoworkerEnginePayload {
            engine_account_id: next_account_id.clone(),
            model_override: None,
        };
        let _ = state.client.set_coworker_engine(agent_id, &payload);
    }

    state.set_coworker_engine(agent_id, next_account_id, None);
    let label = state.active_engine_label(agent_id);
    state.status_banner = Some(format!("Switched Bot harness to {label}."));
    label
}

/// Count currently enabled workspace plugins.
pub fn active_plugins_count(state: &AppState) -> usize {
    state
        .plugin_directory
        .apps
        .iter()
        .filter(|p| p.enabled)
        .count()
}

/// Resolve the display label for the active Eigna model (if any synced).
pub fn active_model_label(state: &AppState) -> String {
    if let Some(selected) = &state.selected_model_id {
        if let Some(m) = state.models.iter().find(|m| &m.id == selected) {
            return format!("{} · {}", m.name, m.version);
        }
        return selected.clone();
    }
    match state.models.first() {
        Some(m) => format!("{} · {}", m.name, m.version),
        None => "Standalone".into(),
    }
}

fn handoff_status_pill(
    kind: HandoffKind,
    status: HandoffStatus,
    theme: &EignaBotsTheme,
) -> (&'static str, Rgba, Rgba) {
    match status {
        HandoffStatus::Running => ("Running", theme.info_bg, theme.info_ink),
        HandoffStatus::Refused => ("Blocked", theme.danger_bg, theme.danger_ink),
        HandoffStatus::Completed => match kind {
            HandoffKind::BotSpawned | HandoffKind::GroupCreated => {
                ("Created", theme.ok_bg, theme.ok_ink)
            }
            HandoffKind::BotToBot | HandoffKind::HarnessSubAgent => {
                ("Replied", theme.ok_bg, theme.ok_ink)
            }
            HandoffKind::PolicyRefused => ("Blocked", theme.danger_bg, theme.danger_ink),
        },
    }
}

/// Formats a compact, responsive ACP transport pill label for a [`BotHandoffEvent`]
/// (`ACP · eigna://`, `ACP · Cloud microVM · eigna://`, `ACP · stdio`, or `ACP · Guard`),
/// appending measured latency once completed.
pub fn format_handoff_transport_badge(ev: &BotHandoffEvent) -> Option<String> {
    let raw = ev
        .transport_label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    let base = if raw.contains("Cloud microVM") {
        "ACP · Cloud microVM · eigna://"
    } else if raw.starts_with("ACP · eigna://") || raw == "pq-eigna://" {
        "ACP · eigna://"
    } else if raw.contains("stdio") {
        "ACP · stdio"
    } else {
        raw
    };
    if ev.status == HandoffStatus::Completed {
        if let Some(ms) = ev.elapsed_ms {
            if ms >= 1000 {
                return Some(format!("{base} · {:.1}s", ms as f64 / 1000.0));
            }
            return Some(format!("{base} · {ms} ms"));
        }
    }
    Some(base.to_string())
}

fn render_handoff_cards(
    state: &AppState,
    handoffs: &[BotHandoffEvent],
    msg_id: &str,
    theme: &EignaBotsTheme,
    harness_palette: &HarnessEffortPalette,
    cx: &mut Context<EignaBotsShell>,
) -> Vec<AnyElement> {
    handoffs
        .iter()
        .enumerate()
        .map(|(hidx, ev)| {
            let from_img = state
                .coworker_by_id(&ev.from_bot_id)
                .map(|c| image_for_coworker(&state.company, c))
                .unwrap_or_else(|| {
                    derive_coworker_bot_dna(&state.company, &ev.from_bot_id, None).image()
                });

            let to_bot = ev
                .to_bot_id
                .as_deref()
                .and_then(|id| state.coworker_by_id(id));

            let arrow_color = match ev.kind {
                HandoffKind::GroupCreated => theme.ok_ink,
                HandoffKind::PolicyRefused => theme.danger_ink,
                HandoffKind::BotToBot | HandoffKind::HarnessSubAgent | HandoffKind::BotSpawned => {
                    harness_palette.primary
                }
            };

            let card_bg = if ev.kind == HandoffKind::PolicyRefused {
                theme.danger_bg
            } else {
                theme.surface_2
            };
            let card_border = if ev.kind == HandoffKind::PolicyRefused {
                theme.danger_ink
            } else {
                theme.line
            };
            let (status_label, status_bg, status_ink) =
                handoff_status_pill(ev.kind, ev.status, theme);
            let transport_badge = format_handoff_transport_badge(ev);
            let is_running = ev.status == HandoffStatus::Running;

            let target_node: AnyElement = if let Some(target_cw) = to_bot {
                let target_img = image_for_coworker(&state.company, target_cw);
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .px_2()
                    .py(px(3.0))
                    .rounded_full()
                    .bg(theme.canvas)
                    .border_1()
                    .border_color(theme.line)
                    .child(
                        div()
                            .size(px(20.0))
                            .flex_shrink_0()
                            .rounded_full()
                            .overflow_hidden()
                            .child(
                                img(target_img)
                                    .size_full()
                                    .rounded_full()
                                    .object_fit(ObjectFit::Cover),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.ink)
                            .child(ev.to_name.clone()),
                    )
                    .into_any_element()
            } else {
                let target_icon = if ev.kind == HandoffKind::GroupCreated {
                    "icons/users.svg"
                } else {
                    "icons/bot.svg"
                };
                let target_tint = if ev.kind == HandoffKind::PolicyRefused {
                    theme.danger_ink
                } else {
                    arrow_color
                };
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .px_2p5()
                    .py(px(3.0))
                    .rounded_full()
                    .bg(theme.canvas)
                    .border_1()
                    .border_color(theme.line)
                    .child(
                        svg()
                            .path(target_icon)
                            .size(px(12.5))
                            .text_color(target_tint),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.ink)
                            .child(ev.to_name.clone()),
                    )
                    .into_any_element()
            };

            let open_group = ev.target_group_id.clone();
            let open_conv = ev.target_conversation_id.clone();
            let open_bot = ev.to_bot_id.clone();
            let target_is_sub_bot = to_bot.is_some_and(crate::api::CoWorker::is_sub_bot);
            let can_open = open_group.is_some() || open_conv.is_some() || open_bot.is_some();

            div()
                .w_full()
                .min_w_0()
                .flex_shrink_0()
                .p_3()
                .rounded(px(14.0))
                .bg(card_bg)
                .border_1()
                .border_color(card_border)
                .flex()
                .flex_col()
                .gap_2()
                // Visual flow row: <(From Bot) ────▶ (Target Bot / Sub-Agent)> + ACP transport & status badges
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .justify_between()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .gap_1p5()
                                // From Bot node
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .px_2()
                                        .py(px(3.0))
                                        .rounded_full()
                                        .bg(theme.canvas)
                                        .border_1()
                                        .border_color(theme.line)
                                        .child(
                                            div()
                                                .size(px(20.0))
                                                .flex_shrink_0()
                                                .rounded_full()
                                                .overflow_hidden()
                                                .child(
                                                    img(from_img)
                                                        .size_full()
                                                        .rounded_full()
                                                        .object_fit(ObjectFit::Cover),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ink)
                                                .child(ev.from_bot_name.clone()),
                                        ),
                                )
                                // Brand-colored handoff connector line + arrow + target Bot kept paired
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(2.0))
                                                .child(
                                                    div()
                                                        .w(px(20.0))
                                                        .h(px(2.0))
                                                        .rounded_full()
                                                        .bg(arrow_color),
                                                )
                                                .child(
                                                    svg()
                                                        .path("icons/arrow-right.svg")
                                                        .size(px(13.0))
                                                        .text_color(arrow_color),
                                                ),
                                        )
                                        // Target Bot / Sub-Agent / Group node
                                        .child(target_node),
                                ),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .gap_1p5()
                                .when_some(transport_badge, |row, badge| {
                                    row.child(
                                        div()
                                            .px_2()
                                            .py(px(2.0))
                                            .rounded_full()
                                            .bg(theme.canvas)
                                            .border_1()
                                            .border_color(theme.line)
                                            .text_size(px(10.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.soft)
                                            .child(badge),
                                    )
                                })
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .px_2()
                                        .py(px(2.0))
                                        .rounded_full()
                                        .bg(status_bg)
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(status_ink)
                                        .when(is_running, |pill| {
                                            pill.child(
                                                div().size(px(5.5)).rounded_full().bg(status_ink),
                                            )
                                        })
                                        .child(status_label),
                                ),
                        ),
                )
                // Summary line + optional Open -> action
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .line_height(px(17.0))
                                .text_color(if ev.kind == HandoffKind::PolicyRefused {
                                    theme.danger_ink
                                } else {
                                    theme.soft
                                })
                                .child(ev.summary.clone()),
                        )
                        .when(can_open, |row| {
                            row.child(
                                div()
                                    .id(SharedString::from(format!("handoff-open-{msg_id}-{hidx}")))
                                    .flex_shrink_0()
                                    .px_2p5()
                                    .py(px(3.5))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.canvas)
                                    .border_1()
                                    .border_color(theme.line_strong)
                                    .hover(|s| s.bg(theme.surface_3))
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.ink)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        if let Some(ref gid) = open_group {
                                            this.open_bot_group(gid, cx);
                                        } else if target_is_sub_bot {
                                            if let Some(ref bid) = open_bot {
                                                let owner_id = this.state.vm_owner_bot_id(bid);
                                                this.state.expanded_sub_bot_ids.insert(bid.clone());
                                                this.state.open_bot_workspace(&owner_id);
                                                this.state.open_right_panel(BotPanelTab::SubBots);
                                                this.update_composer_placeholder(cx);
                                                this.persist_state();
                                                cx.notify();
                                            }
                                        } else if let Some(ref cid) = open_conv {
                                            select_conversation(&mut this.state, cid);
                                            this.state.route = crate::state::Route::Chat;
                                            this.update_composer_placeholder(cx);
                                            this.persist_state();
                                            cx.notify();
                                        } else if let Some(ref bid) = open_bot {
                                            this.open_bot_workspace(bid, cx);
                                        }
                                    }))
                                    .child(if target_is_sub_bot { "Inspect" } else { "Open" })
                                    .child(
                                        svg()
                                            .path("icons/arrow-right.svg")
                                            .size(px(11.0))
                                            .text_color(theme.ink),
                                    ),
                            )
                        }),
                )
                .into_any_element()
        })
        .collect()
}

/// Renders compact monochrome capability pills for Model Picker rows (capped to prevent overflow).
pub(crate) fn render_capability_chips(
    caps: &ModelCapabilities,
    max_chips: usize,
    theme: &EignaBotsTheme,
) -> Vec<AnyElement> {
    caps.tags()
        .into_iter()
        .take(max_chips)
        .map(|tag| {
            let is_media_gen = tag == "Video Gen" || tag == "Image Gen" || tag == "Motion / Swap";
            let is_duplex = tag == "Duplex Live";
            div()
                .flex_shrink_0()
                .px_1p5()
                .py(px(1.0))
                .rounded_full()
                .bg(if is_media_gen {
                    theme.info_bg
                } else if is_duplex {
                    theme.ok_bg
                } else {
                    theme.sunk
                })
                .border_1()
                .border_color(theme.hairline_subtle)
                .text_size(px(9.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if is_media_gen {
                    theme.info_ink
                } else if is_duplex {
                    theme.ok_ink
                } else {
                    theme.muted
                })
                .child(tag)
                .into_any_element()
        })
        .collect()
}

/// Anchor mode for the floating composer `+` popover menu across Chat and Home views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ComposerPlusAnchor {
    AboveChatComposer,
    CenteredHomeComposer,
}

/// Renders the bold, prominent `36x36` circular `+` trigger inside the composer bottom bar.
pub(crate) fn render_composer_plus_button(
    id_prefix: &'static str,
    menu_open: bool,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    div()
        .id(SharedString::from(format!("{id_prefix}-composer-plus-btn")))
        .size(px(36.0))
        .flex_shrink_0()
        .rounded_full()
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .bg(if menu_open {
            theme.sunk
        } else {
            gpui::rgba(0x00000000)
        })
        .border_1()
        .border_color(if menu_open {
            theme.line_strong
        } else {
            gpui::rgba(0x00000000)
        })
        .hover(|s| s.bg(theme.sunk))
        .on_click(cx.listener(|this, _ev, _window, cx| {
            this.state.toggle_composer_plus_menu();
            cx.notify();
        }))
        .child(
            svg()
                .path("icons/plus.svg")
                .size(px(20.0))
                .text_color(if menu_open { theme.ink } else { theme.soft }),
        )
        .into_any_element()
}

/// Renders the floating `+` popover menu with attach/workspace actions and a non-invasive
/// `Model Capabilities` section gated strictly to the active model's real capabilities.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_composer_plus_menu_overlay(
    id_prefix: &'static str,
    caps: &ModelCapabilities,
    active_media_mode: Option<MediaGenMode>,
    state: &AppState,
    theme: &EignaBotsTheme,
    anchor: ComposerPlusAnchor,
    preselect_bot_id: Option<String>,
    include_spawn_bot: bool,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let (primary_items, capability_items) = composer_plus_menu_items(caps, include_spawn_bot);

    let render_row = |item: crate::engines::ComposerPlusMenuItem,
                      is_active: bool,
                      preselect: Option<String>,
                      cx: &mut Context<EignaBotsShell>|
     -> AnyElement {
        let action = item.action;
        let is_eigna_mark = item.icon_path == EIGNA_MARK_ICON_PATH;
        let icon_color = if is_active { theme.ok_ink } else { theme.soft };
        let icon_el: AnyElement = if is_eigna_mark {
            svg()
                .path(item.icon_path)
                .w(px(11.0))
                .h(px(16.5))
                .flex_shrink_0()
                .text_color(icon_color)
                .into_any_element()
        } else {
            svg()
                .path(item.icon_path)
                .size(px(16.0))
                .flex_shrink_0()
                .text_color(icon_color)
                .into_any_element()
        };

        div()
            .id(SharedString::from(format!(
                "{id_prefix}-plus-item-{}",
                item.id_slug
            )))
            .w_full()
            .px_2p5()
            .py_2()
            .rounded(px(10.0))
            .cursor_pointer()
            .bg(if is_active {
                theme.ok_bg
            } else {
                gpui::rgba(0x00000000)
            })
            .hover(|s| s.bg(theme.sunk))
            .flex()
            .items_center()
            .justify_between()
            .gap_2p5()
            .on_click(cx.listener(move |this, _ev, window, cx| {
                this.state.composer_plus_menu_open = false;
                match action {
                    ComposerPlusAction::AddPhotosAndFiles => {
                        this.trigger_file_attach(cx);
                    }
                    ComposerPlusAction::AddReferenceImage => {
                        this.trigger_ref_image_attach(cx);
                    }
                    ComposerPlusAction::AddDrivingVideo => {
                        this.trigger_ref_video_attach(cx);
                    }
                    ComposerPlusAction::ImportSessions => {
                        this.state.open_settings(SettingsTab::Imports);
                        cx.notify();
                    }
                    ComposerPlusAction::NewGroup => {
                        this.open_create_group_modal(preselect.as_deref(), window, cx);
                    }
                    ComposerPlusAction::SpawnBot => {
                        this.trigger_inline_spawn_from_composer(window, cx);
                    }
                    ComposerPlusAction::CreateVideo => {
                        this.set_media_gen_mode(MediaGenMode::Video, cx);
                    }
                    ComposerPlusAction::MotionTransfer => {
                        this.set_media_gen_mode(MediaGenMode::Motion, cx);
                    }
                    ComposerPlusAction::CharacterSwap => {
                        this.set_media_gen_mode(MediaGenMode::Swap, cx);
                    }
                    ComposerPlusAction::CreateImage => {
                        this.set_media_gen_mode(MediaGenMode::Image, cx);
                    }
                    ComposerPlusAction::TalkLive => {
                        this.toggle_live_duplex_action(cx);
                    }
                }
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .child(
                        div()
                            .size(px(26.0))
                            .flex_shrink_0()
                            .rounded(px(8.0))
                            .bg(theme.surface_3)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon_el),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.ink)
                                    .child(item.title),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.0))
                                    .text_color(theme.muted)
                                    .child(item.subtitle),
                            ),
                    ),
            )
            .when(is_active, |row| {
                row.child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(div().size(px(6.0)).rounded_full().bg(theme.ok_ink))
                        .child(
                            div()
                                .text_size(px(10.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ok_ink)
                                .child("Active"),
                        ),
                )
            })
            .into_any_element()
    };

    let primary_rows: Vec<AnyElement> = primary_items
        .into_iter()
        .map(|item| render_row(item, false, preselect_bot_id.clone(), cx))
        .collect();

    let capability_rows: Vec<AnyElement> = capability_items
        .into_iter()
        .map(|item| {
            let is_active = match item.action {
                ComposerPlusAction::CreateVideo => active_media_mode == Some(MediaGenMode::Video),
                ComposerPlusAction::MotionTransfer => {
                    active_media_mode == Some(MediaGenMode::Motion)
                }
                ComposerPlusAction::CharacterSwap => active_media_mode == Some(MediaGenMode::Swap),
                ComposerPlusAction::CreateImage => active_media_mode == Some(MediaGenMode::Image),
                ComposerPlusAction::TalkLive => state.live_duplex_active,
                _ => false,
            };
            render_row(item, is_active, preselect_bot_id.clone(), cx)
        })
        .collect();

    let menu_card = div()
        .id(SharedString::from(format!("{id_prefix}-plus-menu-card")))
        .w(px(320.0))
        .max_w_full()
        .max_h(px(430.0))
        .overflow_y_scroll()
        .p_2()
        .rounded(px(16.0))
        .bg(theme.surface_2)
        .border_1()
        .border_color(theme.line_strong)
        .shadow(vec![BoxShadow {
            color: hsla(0.0, 0.0, 0.0, 0.28),
            offset: point(px(0.0), px(8.0)),
            blur_radius: px(24.0),
            spread_radius: px(0.0),
        }])
        .flex()
        .flex_col()
        .gap(px(2.0))
        .on_click(|_ev, _window, cx| {
            cx.stop_propagation();
        })
        .children(primary_rows)
        .when(!capability_rows.is_empty(), |card| {
            card.child(
                div()
                    .my_1()
                    .pt_2()
                    .px_2p5()
                    .border_t_1()
                    .border_color(theme.hairline_subtle)
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.muted)
                    .child("Model Capabilities"),
            )
            .children(capability_rows)
        });

    let backdrop = div()
        .id(SharedString::from(format!(
            "{id_prefix}-plus-menu-backdrop"
        )))
        .absolute()
        .inset_0()
        .flex()
        .flex_col()
        .items_center()
        .on_click(cx.listener(|this, _ev, _window, cx| {
            this.state.composer_plus_menu_open = false;
            cx.notify();
        }));

    match anchor {
        ComposerPlusAnchor::AboveChatComposer => backdrop
            .justify_end()
            .px_6()
            .pb(px(138.0))
            .child(
                div()
                    .w_full()
                    .max_w(px(CHAT_COLUMN_MAX_WIDTH))
                    .flex()
                    .justify_start()
                    .child(menu_card),
            )
            .into_any_element(),
        ComposerPlusAnchor::CenteredHomeComposer => backdrop
            .justify_center()
            .px_8()
            .py_6()
            .child(
                div()
                    .w_full()
                    .max_w(px(HOME_COLUMN_MAX_WIDTH))
                    .flex()
                    .justify_start()
                    .child(menu_card),
            )
            .into_any_element(),
    }
}

/// Renders at most ONE super compact inline active-mode chip beside the `+` button so pure media
/// models keep aspect/duration controls reachable without cluttering the composer with pill rows.
pub(crate) fn render_compact_active_mode_chip(
    id_prefix: &'static str,
    caps: &ModelCapabilities,
    active_mode: MediaGenMode,
    state: &AppState,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let icon_path = if active_mode == MediaGenMode::Image {
        "icons/image.svg"
    } else {
        "icons/film.svg"
    };
    let can_dismiss_to_text = caps.text_out && caps.tools;

    div()
        .flex_shrink_0()
        .h(px(28.0))
        .px_2()
        .rounded_full()
        .bg(theme.sunk)
        .border_1()
        .border_color(theme.line)
        .flex()
        .items_center()
        .gap_1()
        .child(
            div()
                .id(SharedString::from(format!(
                    "{id_prefix}-compact-mode-trigger"
                )))
                .px_1()
                .rounded_full()
                .cursor_pointer()
                .hover(|s| s.text_color(theme.ink))
                .flex()
                .items_center()
                .gap_1()
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.ink)
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.state.toggle_composer_plus_menu();
                    cx.notify();
                }))
                .child(
                    svg()
                        .path(icon_path)
                        .size(px(12.0))
                        .flex_shrink_0()
                        .text_color(theme.soft),
                )
                .child(active_mode.label()),
        )
        .when(active_mode != MediaGenMode::Image, |chip| {
            chip.child(
                div()
                    .id(SharedString::from(format!(
                        "{id_prefix}-compact-aspect-cycle"
                    )))
                    .px_1p5()
                    .py(px(1.5))
                    .rounded_full()
                    .cursor_pointer()
                    .bg(theme.surface)
                    .border_1()
                    .border_color(theme.hairline_subtle)
                    .hover(|s| s.border_color(theme.line_strong).text_color(theme.ink))
                    .text_size(px(10.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.soft)
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.cycle_video_aspect_preset(cx);
                    }))
                    .child(state.video_aspect_preset.label()),
            )
        })
        .when(active_mode == MediaGenMode::Video, |chip| {
            chip.child(
                div()
                    .id(SharedString::from(format!(
                        "{id_prefix}-compact-duration-toggle"
                    )))
                    .px_1p5()
                    .py(px(1.5))
                    .rounded_full()
                    .cursor_pointer()
                    .bg(theme.surface)
                    .border_1()
                    .border_color(theme.hairline_subtle)
                    .hover(|s| s.border_color(theme.line_strong).text_color(theme.ink))
                    .text_size(px(10.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.soft)
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.toggle_video_duration_secs(cx);
                    }))
                    .child(format!("{}s", state.video_duration_secs)),
            )
        })
        .when(active_mode == MediaGenMode::Image, |chip| {
            chip.child(
                div()
                    .px_1()
                    .text_size(px(10.0))
                    .text_color(theme.muted)
                    .child("1024px"),
            )
        })
        .when(can_dismiss_to_text, |chip| {
            chip.child(
                div()
                    .id(SharedString::from(format!(
                        "{id_prefix}-compact-mode-clear"
                    )))
                    .px_1()
                    .cursor_pointer()
                    .text_size(px(11.0))
                    .text_color(theme.muted)
                    .hover(|s| s.text_color(theme.ink))
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.dismiss_media_gen_mode(cx);
                    }))
                    .child("×"),
            )
        })
        .into_any_element()
}

/// Renders a single slender strip ONLY when Motion or Swap mode is active, exposing the required
/// driving video attachment, performer consent toggle, and source audio toggle cleanly.
pub(crate) fn render_video_edit_strip(
    id_prefix: &'static str,
    state: &AppState,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let ref_video_name = state.ref_video_name.clone();
    let consent_confirmed = state.performer_consent_confirmed;
    let keep_audio = state.keep_source_audio;

    let ref_vid_control: AnyElement = if let Some(vname) = ref_video_name {
        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_1p5()
            .px_2p5()
            .py(px(3.0))
            .rounded_full()
            .bg(theme.surface)
            .border_1()
            .border_color(theme.line_strong)
            .child(
                svg()
                    .path("icons/film.svg")
                    .size(px(12.0))
                    .flex_shrink_0()
                    .text_color(theme.ink),
            )
            .child(
                div()
                    .max_w(px(140.0))
                    .truncate()
                    .text_size(px(10.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.ink)
                    .child(vname),
            )
            .child(
                div()
                    .id(SharedString::from(format!("{id_prefix}-clear-ref-video")))
                    .px_1()
                    .cursor_pointer()
                    .text_size(px(10.5))
                    .text_color(theme.muted)
                    .hover(|s| s.text_color(theme.ink))
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.clear_ref_video_action(cx);
                    }))
                    .child("×"),
            )
            .into_any_element()
    } else {
        div()
            .id(SharedString::from(format!("{id_prefix}-ref-video-btn")))
            .flex_shrink_0()
            .px_2p5()
            .py(px(3.0))
            .rounded_full()
            .cursor_pointer()
            .bg(theme.sunk)
            .border_1()
            .border_color(theme.line_strong)
            .hover(|s| s.bg(theme.surface).text_color(theme.ink))
            .flex()
            .items_center()
            .gap_1p5()
            .text_size(px(10.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.ink)
            .on_click(cx.listener(|this, _ev, _window, cx| {
                this.trigger_ref_video_attach(cx);
            }))
            .child(
                svg()
                    .path("icons/film.svg")
                    .size(px(12.0))
                    .flex_shrink_0()
                    .text_color(theme.ink),
            )
            .child("Driving video")
            .into_any_element()
    };

    div()
        .w_full()
        .min_w_0()
        .flex_shrink_0()
        .flex()
        .items_center()
        .flex_wrap()
        .gap_1p5()
        .child(ref_vid_control)
        .child(
            div()
                .id(SharedString::from(format!("{id_prefix}-consent-toggle")))
                .flex_shrink_0()
                .px_2p5()
                .py(px(2.5))
                .rounded_full()
                .cursor_pointer()
                .bg(if consent_confirmed {
                    theme.ok_bg
                } else {
                    theme.warn_bg
                })
                .border_1()
                .border_color(if consent_confirmed {
                    theme.ok_ink
                } else {
                    theme.line
                })
                .hover(|s| s.border_color(theme.line_strong))
                .text_size(px(10.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if consent_confirmed {
                    theme.ok_ink
                } else {
                    theme.warn_ink
                })
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.toggle_performer_consent_action(cx);
                }))
                .child(if consent_confirmed {
                    "✓ Consent confirmed"
                } else {
                    "☐ Confirm performer consent"
                }),
        )
        .child(
            div()
                .id(SharedString::from(format!("{id_prefix}-keep-audio-toggle")))
                .flex_shrink_0()
                .px_2p5()
                .py(px(2.5))
                .rounded_full()
                .cursor_pointer()
                .bg(if keep_audio {
                    theme.info_bg
                } else {
                    theme.sunk
                })
                .border_1()
                .border_color(if keep_audio {
                    theme.line_strong
                } else {
                    theme.hairline_subtle
                })
                .hover(|s| s.border_color(theme.line_strong))
                .text_size(px(10.5))
                .font_weight(if keep_audio {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if keep_audio {
                    theme.info_ink
                } else {
                    theme.muted
                })
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.toggle_keep_source_audio_action(cx);
                }))
                .child(if keep_audio {
                    "♪ Keep audio"
                } else {
                    "♪ Keep audio · Off"
                }),
        )
        .into_any_element()
}

/// Renders the quiet, non-invasive `Model Capabilities` informational row tucked beneath the composer.
pub(crate) fn render_model_capabilities_caption(
    caps: &ModelCapabilities,
    theme: &EignaBotsTheme,
    max_w_px: f32,
) -> AnyElement {
    div()
        .w_full()
        .max_w(px(max_w_px))
        .pt_1p5()
        .px_2()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .truncate()
                .text_size(px(11.0))
                .text_color(theme.ink_faint)
                .child(caps.capabilities_caption()),
        )
        .into_any_element()
}

/// Renders the crisp icon-only `34x34` Microphone button for dictation (`/v1/audio/transcriptions`),
/// replacing the old text `"Dictate"` pill.
pub(crate) fn render_dictate_mic_button(
    id_prefix: &'static str,
    active: bool,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let info_ink = theme.info_ink;
    div()
        .id(SharedString::from(format!("{id_prefix}-dictate-btn")))
        .relative()
        .size(px(34.0))
        .flex_shrink_0()
        .rounded_full()
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .bg(if active {
            theme.info_bg
        } else {
            gpui::rgba(0x00000000)
        })
        .border_1()
        .border_color(if active {
            theme.info_ink
        } else {
            gpui::rgba(0x00000000)
        })
        .hover(|s| s.bg(theme.sunk))
        .on_click(cx.listener(|this, _ev, window, cx| {
            this.toggle_dictation_action(window, cx);
        }))
        .child(
            svg()
                .path("icons/mic.svg")
                .size(px(18.0))
                .text_color(if active { theme.info_ink } else { theme.soft }),
        )
        .when(active, |btn| {
            btn.child(
                div()
                    .absolute()
                    .top(px(5.0))
                    .right(px(5.0))
                    .size(px(6.0))
                    .rounded_full()
                    .with_animation(
                        ElementId::Name(SharedString::from(format!(
                            "{id_prefix}-dictate-pulse-dot"
                        ))),
                        Animation::new(Duration::from_millis(900))
                            .repeat()
                            .with_easing(pulsating_between(0.35, 1.0)),
                        move |dot, alpha| dot.bg(with_alpha(info_ink, alpha)),
                    ),
            )
        })
        .into_any_element()
}

/// Renders the animated 7-crossing Eigna Mark circular hero Talk button strictly when
/// `caps.audio_duplex_live == true` (zero animation work on non-duplex models).
pub(crate) fn render_duplex_eigna_talk_button(
    id_prefix: &'static str,
    active: bool,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let cycle_ms = if active { 720 } else { 1120 };
    let button_bg = if active { theme.ok_ink } else { theme.accent };
    let icon_color = if active {
        theme.canvas
    } else {
        theme.accent_ink
    };
    let halo_color = if active { theme.ok_ink } else { theme.accent };
    let anim_id = ElementId::Name(SharedString::from(format!(
        "{id_prefix}-eigna-duplex-wave-{}",
        if active { "active" } else { "idle" }
    )));

    let base_btn = div()
        .id(SharedString::from(format!("{id_prefix}-live-duplex-btn")))
        .size(px(36.0))
        .flex_shrink_0()
        .rounded_full()
        .cursor_pointer()
        .bg(button_bg)
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _ev, _window, cx| {
            this.toggle_live_duplex_action(cx);
        }));

    let animated_mark = div().flex().items_center().justify_center().with_animation(
        anim_id,
        Animation::new(Duration::from_millis(cycle_ms)).repeat(),
        move |slot, delta| {
            let frame_count = EIGNA_VOICE_FRAME_PATHS.len();
            let frame_idx = ((delta * frame_count as f32) as usize) % frame_count;
            let frame_path = EIGNA_VOICE_FRAME_PATHS[frame_idx];
            slot.child(
                svg()
                    .path(frame_path)
                    .w(px(13.3))
                    .h(px(20.0))
                    .text_color(icon_color),
            )
        },
    );

    if active {
        base_btn
            .child(animated_mark)
            .with_animation(
                ElementId::Name(SharedString::from(format!("{id_prefix}-eigna-duplex-glow"))),
                Animation::new(Duration::from_millis(950))
                    .repeat()
                    .with_easing(pulsating_between(0.45, 1.0)),
                move |btn, pulse| {
                    btn.shadow(vec![BoxShadow {
                        color: with_alpha(halo_color, 0.45 * pulse).into(),
                        offset: point(px(0.0), px(0.0)),
                        blur_radius: px(8.0 + 6.0 * pulse),
                        spread_radius: px(1.0 + 1.5 * pulse),
                    }])
                },
            )
            .into_any_element()
    } else {
        base_btn
            .hover(|s| s.opacity(0.90))
            .child(animated_mark)
            .into_any_element()
    }
}

/// Parses `WxH` or `W:H` dimension strings (e.g. `"480x832"`, `"1280x720"`, `"9:16"`).
pub fn parse_size_dimensions(size: &str) -> Option<(u32, u32)> {
    let clean = size.trim().to_ascii_lowercase();
    let (w_str, h_str) = clean.split_once('x').or_else(|| clean.split_once(':'))?;
    let w = w_str.trim().parse::<u32>().ok()?;
    let h = h_str.trim().parse::<u32>().ok()?;
    if w == 0 || h == 0 {
        return None;
    }
    Some((w, h))
}

/// Computes aspect-matched `(width_px, height_px)` for in-thread asset generation skeleton cards.
pub fn skeleton_dimensions_px(kind: AssetSkeletonKind, size: &str) -> (f32, f32) {
    match kind {
        AssetSkeletonKind::Video => match parse_size_dimensions(size) {
            Some((w, h)) if h > w => (228.0, 405.0),
            Some((w, h)) if w > h => (360.0, 202.0),
            Some(_) => (260.0, 260.0),
            None => (228.0, 405.0),
        },
        AssetSkeletonKind::Image => match parse_size_dimensions(size) {
            Some((w, h)) if h > w => (220.0, 294.0),
            Some((w, h)) if w > h => (340.0, 226.0),
            _ => (268.0, 268.0),
        },
        AssetSkeletonKind::Audio => (360.0, 96.0),
    }
}

/// Computes aspect-matched `(width_px, height_px)` for completed inline video preview cards in chat.
pub fn inline_video_card_dimensions_px(size: &str) -> (f32, f32) {
    match parse_size_dimensions(size) {
        Some((w, h)) if h > w => (248.0, 440.0),
        Some((w, h)) if w > h => (380.0, 214.0),
        _ => (280.0, 280.0),
    }
}

/// Computes aspect-matched `(width_px, height_px)` for completed inline image previews in chat.
pub fn inline_image_card_dimensions_px(size: &str) -> (f32, f32) {
    match parse_size_dimensions(size) {
        Some((w, h)) if h > w => (260.0, 360.0),
        Some((w, h)) if w > h => (360.0, 240.0),
        _ => (320.0, 320.0),
    }
}

/// Extracts an integer percentage `0..=100` from a media progress string like `"Generating video... 40%"`.
pub fn parse_progress_percent(progress: Option<&str>) -> Option<u8> {
    let text = progress?.trim();
    let pct_idx = text.find('%')?;
    let prefix = &text[..pct_idx];
    let digits: String = prefix
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse::<u16>().ok().map(|n| n.min(100) as u8)
}

/// Human-readable status headline displayed inside an active Asset-Type Skeleton Card.
pub fn skeleton_status_label(active: &ActiveMediaGeneration) -> String {
    match (active.skeleton_kind, active.mode) {
        (AssetSkeletonKind::Video, Some(MediaGenMode::Motion)) => "Motion transfer".into(),
        (AssetSkeletonKind::Video, Some(MediaGenMode::Swap)) => "Character swap".into(),
        (AssetSkeletonKind::Video, _) => {
            let aspect = VideoAspectPreset::badge_for_size(&active.size);
            match active.seconds {
                Some(secs) => format!("Generating {aspect} · {secs}s"),
                None => format!("Generating {aspect}"),
            }
        }
        (AssetSkeletonKind::Image, _) => "Generating image".into(),
        (AssetSkeletonKind::Audio, _) => "Generating audio".into(),
    }
}

/// Resolves existing `(poster_path, preview_frames)` for a generated asset, checking both stored
/// metadata and deterministic workspace sidecars so videos from previous sessions also preview cleanly.
pub fn resolved_media_preview_paths(asset: &GeneratedMediaAsset) -> (Option<String>, Vec<String>) {
    match asset.kind {
        GeneratedMediaKind::Image => {
            let img_path = std::path::Path::new(&asset.path);
            let exists = img_path.metadata().map(|m| m.len() > 0).unwrap_or(false);
            (exists.then(|| asset.path.clone()), Vec::new())
        }
        GeneratedMediaKind::Video => {
            let mp4_path = std::path::Path::new(&asset.path);
            let mut frames: Vec<String> = asset
                .preview_frames
                .iter()
                .filter(|p| {
                    std::path::Path::new(p)
                        .metadata()
                        .map(|m| m.len() > 0)
                        .unwrap_or(false)
                })
                .cloned()
                .collect();
            if frames.is_empty() {
                let sibling_frames = video_frames_dir_for_mp4(mp4_path);
                frames = collect_extracted_video_frames(&sibling_frames);
            }
            let poster = asset
                .poster_path
                .as_ref()
                .filter(|p| {
                    std::path::Path::new(p)
                        .metadata()
                        .map(|m| m.len() > 0)
                        .unwrap_or(false)
                })
                .cloned()
                .or_else(|| {
                    let sibling = video_poster_path_for_mp4(mp4_path);
                    sibling
                        .metadata()
                        .map(|m| m.len() > 0)
                        .unwrap_or(false)
                        .then(|| sibling.to_string_lossy().to_string())
                })
                .or_else(|| frames.first().cloned());
            (poster, frames)
        }
    }
}

/// Builds the clean top badge label for a generated media card (never includes raw filesystem paths).
pub fn generated_media_badge_label(asset: &GeneratedMediaAsset) -> String {
    match asset.kind {
        GeneratedMediaKind::Video => {
            let aspect = VideoAspectPreset::badge_for_size(&asset.size);
            match asset.seconds {
                Some(secs) => format!("VIDEO · {aspect} · {secs}s"),
                None => format!("VIDEO · {aspect}"),
            }
        }
        GeneratedMediaKind::Image => format!("IMAGE · {}", asset.size),
    }
}

/// Renders an animated, aspect-ratio-matched Asset-Type Shimmer Skeleton Card inside the assistant
/// chat bubble while video, image, or voice/audio generation is in progress.
fn render_asset_generation_skeleton(
    active: &ActiveMediaGeneration,
    progress_text: Option<&str>,
    theme: &EignaBotsTheme,
) -> AnyElement {
    let status_label = skeleton_status_label(active);
    let pct = parse_progress_percent(progress_text);
    let model_pill_text = if active.model_id.trim().is_empty() {
        active.model_label.clone()
    } else {
        active.model_id.clone()
    };

    if active.skeleton_kind == AssetSkeletonKind::Audio {
        let accent = theme.info_ink;
        let bar_count = 16usize;
        return div()
            .w(px(360.0))
            .max_w_full()
            .p_3p5()
            .rounded(px(16.0))
            .bg(theme.surface_2)
            .border_1()
            .border_color(theme.line)
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                svg()
                                    .path("icons/audio-lines.svg")
                                    .size(px(14.0))
                                    .flex_shrink_0()
                                    .text_color(theme.info_ink),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.ink)
                                    .child(status_label),
                            ),
                    )
                    .child(
                        div()
                            .px_2()
                            .py(px(1.5))
                            .rounded_full()
                            .bg(theme.sunk)
                            .text_size(px(10.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.soft)
                            .child(model_pill_text),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .h(px(36.0))
                    .px_2()
                    .rounded(px(10.0))
                    .bg(theme.sunk)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(4.0))
                    .with_animation(
                        ElementId::Name(SharedString::from("audio-skeleton-wave")),
                        Animation::new(Duration::from_millis(1200)).repeat(),
                        move |row, delta| {
                            let phase = delta * std::f32::consts::TAU;
                            let bars = (0..bar_count).map(|idx| {
                                let offset = idx as f32 * 0.45;
                                let wave = ((phase + offset).sin() * 0.5 + 0.5).clamp(0.15, 1.0);
                                let h = 6.0 + wave * 20.0;
                                div()
                                    .w(px(4.0))
                                    .h(px(h))
                                    .rounded_full()
                                    .bg(with_alpha(accent, 0.45 + 0.45 * wave))
                            });
                            row.children(bars)
                        },
                    ),
            )
            .into_any_element();
    }

    let (card_w, card_h) = skeleton_dimensions_px(active.skeleton_kind, &active.size);
    let top_badge = match (active.skeleton_kind, active.mode) {
        (AssetSkeletonKind::Video, Some(MediaGenMode::Motion)) => {
            format!(
                "MOTION · {}",
                VideoAspectPreset::badge_for_size(&active.size)
            )
        }
        (AssetSkeletonKind::Video, Some(MediaGenMode::Swap)) => {
            format!("SWAP · {}", VideoAspectPreset::badge_for_size(&active.size))
        }
        (AssetSkeletonKind::Video, _) => {
            let aspect = VideoAspectPreset::badge_for_size(&active.size);
            match active.seconds {
                Some(secs) => format!("VIDEO · {aspect} · {secs}s"),
                None => format!("VIDEO · {aspect}"),
            }
        }
        (AssetSkeletonKind::Image, _) => format!("IMAGE · {}", active.size),
        (AssetSkeletonKind::Audio, _) => "AUDIO".into(),
    };

    let shimmer_highlight = gpui::rgb(0xffffff);
    let shimmer_alpha = if theme.mode == ThemeMode::Dark {
        0.09
    } else {
        0.55
    };
    let shimmer_w = (card_w * 0.45).clamp(64.0, 140.0);
    let shimmer_id = ElementId::Name(SharedString::from(format!(
        "asset-skeleton-shimmer-{:?}-{}",
        active.skeleton_kind, active.size
    )));
    let pulse_id = ElementId::Name(SharedString::from(format!(
        "asset-skeleton-emblem-{:?}",
        active.skeleton_kind
    )));

    let emblem_bg = theme.surface_3;
    let emblem_border = theme.line_strong;
    let emblem_ink = theme.ink;
    let is_video = active.skeleton_kind == AssetSkeletonKind::Video;
    let track_w = (card_w - 28.0).max(80.0);
    let progress_bar: AnyElement = if let Some(percent) = pct {
        let fill_w = (track_w * (percent as f32 / 100.0)).clamp(6.0, track_w);
        div()
            .w_full()
            .h(px(5.0))
            .rounded_full()
            .overflow_hidden()
            .bg(theme.sunk)
            .child(
                div()
                    .w(px(fill_w))
                    .h_full()
                    .rounded_full()
                    .bg(theme.info_ink),
            )
            .into_any_element()
    } else {
        let bar_shimmer_w = (track_w * 0.36).clamp(32.0, 96.0);
        let accent = theme.info_ink;
        div()
            .w_full()
            .h(px(5.0))
            .rounded_full()
            .overflow_hidden()
            .bg(theme.sunk)
            .relative()
            .with_animation(
                ElementId::Name(SharedString::from(format!(
                    "asset-skeleton-bar-{:?}",
                    active.skeleton_kind
                ))),
                Animation::new(Duration::from_millis(1350)).repeat(),
                move |track, delta| {
                    let x = shimmer_offset_px(track_w, bar_shimmer_w, delta);
                    track.child(
                        div()
                            .absolute()
                            .left(px(x))
                            .top_0()
                            .w(px(bar_shimmer_w))
                            .h_full()
                            .rounded_full()
                            .bg(with_alpha(accent, 0.78)),
                    )
                },
            )
            .into_any_element()
    };

    let percent_label = pct.map(|p| format!("{p}%"));

    div()
        .w(px(card_w))
        .max_w_full()
        .h(px(card_h))
        .rounded(px(16.0))
        .overflow_hidden()
        .relative()
        .bg(theme.surface_2)
        .border_1()
        .border_color(theme.line)
        // Continuous horizontal shimmer sweep across the skeleton canvas
        .child(div().absolute().inset_0().overflow_hidden().with_animation(
            shimmer_id,
            Animation::new(Duration::from_millis(1650)).repeat(),
            move |canvas, delta| {
                let x = shimmer_offset_px(card_w, shimmer_w, delta);
                canvas.child(
                    div()
                        .absolute()
                        .left(px(x))
                        .top_0()
                        .w(px(shimmer_w))
                        .h_full()
                        .bg(with_alpha(shimmer_highlight, shimmer_alpha * 0.45))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .w(px(shimmer_w * 0.45))
                                .h_full()
                                .bg(with_alpha(shimmer_highlight, shimmer_alpha)),
                        ),
                )
            },
        ))
        // Foreground layout: top pills, centered pulsing emblem, bottom status & progress bar
        .child(
            div()
                .relative()
                .size_full()
                .p_3()
                .flex()
                .flex_col()
                .justify_between()
                // Top pills
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .flex_wrap()
                        .gap_1p5()
                        .child(
                            div()
                                .px_2()
                                .py(px(2.0))
                                .rounded_full()
                                .bg(theme.info_bg)
                                .text_size(px(10.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.info_ink)
                                .child(top_badge),
                        )
                        .child(
                            div()
                                .px_2()
                                .py(px(2.0))
                                .rounded_full()
                                .bg(theme.surface_3)
                                .border_1()
                                .border_color(theme.hairline_subtle)
                                .text_size(px(10.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.soft)
                                .child(model_pill_text),
                        ),
                )
                // Centered pulsing emblem
                .child(
                    div().w_full().flex().items_center().justify_center().child(
                        div()
                            .size(px(54.0))
                            .rounded_full()
                            .border_1()
                            .border_color(emblem_border)
                            .flex()
                            .items_center()
                            .justify_center()
                            .with_animation(
                                pulse_id,
                                Animation::new(Duration::from_millis(1400))
                                    .repeat()
                                    .with_easing(pulsating_between(0.55, 1.0)),
                                move |circle, pulse| {
                                    circle.bg(with_alpha(emblem_bg, 0.55 + 0.45 * pulse)).child(
                                        div().flex().items_center().gap(px(3.0)).child(
                                            svg()
                                                .path(if is_video {
                                                    "icons/film.svg"
                                                } else {
                                                    "icons/image.svg"
                                                })
                                                .size(px(20.0))
                                                .text_color(with_alpha(
                                                    emblem_ink,
                                                    0.55 + 0.45 * pulse,
                                                )),
                                        ),
                                    )
                                },
                            ),
                    ),
                )
                // Bottom live status + progress bar
                .child(
                    div()
                        .w_full()
                        .p_2p5()
                        .rounded(px(12.0))
                        .bg(theme.surface_1)
                        .border_1()
                        .border_color(theme.hairline_subtle)
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .child(status_label),
                                )
                                .when_some(percent_label, |row, pct_str| {
                                    row.child(
                                        div()
                                            .flex_shrink_0()
                                            .px_1p5()
                                            .py(px(1.0))
                                            .rounded_full()
                                            .bg(theme.info_bg)
                                            .font_family(ui_mono_font_family())
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.info_ink)
                                            .child(pct_str),
                                    )
                                }),
                        )
                        .child(progress_bar),
                ),
        )
        .into_any_element()
}

/// Renders the Inline Visual Media Card directly inside an assistant chat bubble for generated
/// PNG/JPG/WEBP images and MP4 videos without exposing raw filesystem paths.
fn render_generated_media_card(
    msg_id: &str,
    asset: &GeneratedMediaAsset,
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let state = &shell.state;
    let badge_text = generated_media_badge_label(asset);
    let model_label = asset.model_id.clone();
    let path_open = asset.path.clone();
    let path_reveal = asset.path.clone();
    let path_copy = asset.path.clone();
    let (poster_path, preview_frames) = resolved_media_preview_paths(asset);

    if asset.kind == GeneratedMediaKind::Image {
        let path_open_img = asset.path.clone();
        let path_save = asset.path.clone();
        let (img_w, img_h) = inline_image_card_dimensions_px(&asset.size);
        let visual_el: AnyElement = if let Some(ref existing_img) = poster_path {
            div()
                .id(SharedString::from(format!("media-img-surface-{msg_id}")))
                .w(px(img_w))
                .max_w(px(360.0))
                .max_h(px(420.0))
                .rounded(px(14.0))
                .overflow_hidden()
                .cursor_pointer()
                .relative()
                .bg(theme.sunk)
                .border_1()
                .border_color(theme.line)
                .hover(|s| s.border_color(theme.line_strong))
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    if let Err(err) = open_target(&path_open_img) {
                        this.state.status_banner = Some(err);
                        cx.notify();
                    }
                }))
                .child(
                    img(std::path::PathBuf::from(existing_img))
                        .w(px(img_w))
                        .h(px(img_h))
                        .max_w(px(360.0))
                        .max_h(px(420.0))
                        .rounded(px(14.0))
                        .object_fit(ObjectFit::Contain),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(8.0))
                        .left(px(8.0))
                        .right(px(8.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_1p5()
                        .child(
                            div()
                                .px_2()
                                .py(px(2.0))
                                .rounded_full()
                                .bg(gpui::rgba(0x0d0e10b8))
                                .text_size(px(10.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(gpui::rgb(0xffffff))
                                .child(badge_text),
                        )
                        .child(
                            div()
                                .px_2()
                                .py(px(2.0))
                                .rounded_full()
                                .bg(gpui::rgba(0x0d0e10b8))
                                .text_size(px(10.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(gpui::rgb(0xe5e7eb))
                                .child(model_label),
                        ),
                )
                .into_any_element()
        } else {
            div()
                .w(px(img_w))
                .max_w(px(360.0))
                .h(px(160.0))
                .rounded(px(14.0))
                .bg(theme.surface_2)
                .border_1()
                .border_color(theme.line)
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .child(
                    svg()
                        .path("icons/image.svg")
                        .size(px(22.0))
                        .text_color(theme.muted),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted)
                        .child("Image preview unavailable"),
                )
                .into_any_element()
        };

        return div()
            .flex()
            .flex_col()
            .gap_2()
            .child(visual_el)
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        div()
                            .id(SharedString::from(format!("media-open-{msg_id}")))
                            .px_2p5()
                            .py_1()
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.surface_2)
                            .border_1()
                            .border_color(theme.line)
                            .hover(|s| s.bg(theme.surface_3).border_color(theme.line_strong))
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.ink)
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                if let Err(err) = open_target(&path_open) {
                                    this.state.status_banner = Some(err);
                                    cx.notify();
                                }
                            }))
                            .child("Open"),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("media-copy-{msg_id}")))
                            .px_2p5()
                            .py_1()
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.canvas)
                            .border_1()
                            .border_color(theme.line)
                            .hover(|s| s.border_color(theme.line_strong))
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.ink)
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                let p = std::path::PathBuf::from(&path_copy);
                                match crate::clipboard_media::copy_file_to_system_clipboard(&p) {
                                    Ok(()) => {
                                        this.state.status_banner =
                                            Some("Copied image to clipboard.".into());
                                    }
                                    Err(_) => {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            path_copy.clone(),
                                        ));
                                        this.state.status_banner =
                                            Some("Copied image path to clipboard.".into());
                                    }
                                }
                                cx.notify();
                            }))
                            .child("Copy"),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("media-reveal-{msg_id}")))
                            .px_2p5()
                            .py_1()
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.canvas)
                            .border_1()
                            .border_color(theme.line)
                            .hover(|s| s.border_color(theme.line_strong))
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.soft)
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                if let Err(err) = reveal_path_in_file_manager(&path_reveal) {
                                    this.state.status_banner = Some(err);
                                    cx.notify();
                                }
                            }))
                            .child("Reveal in Finder"),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("media-save-copy-{msg_id}")))
                            .px_2p5()
                            .py_1()
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.canvas)
                            .border_1()
                            .border_color(theme.line)
                            .hover(|s| s.border_color(theme.line_strong))
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.soft)
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                this.trigger_save_media_copy(path_save.clone(), cx);
                            }))
                            .child("Save Copy"),
                    ),
            )
            .into_any_element();
    }

    // Video inline preview card with pre-decoded synchronous BGRA GPU frames + native Audio/Save/Finder actions.
    let (vid_w, vid_h) = inline_video_card_dimensions_px(&asset.size);
    let cached_frame_count = shell.cached_inline_video_frame_count(msg_id);
    let is_extracting = state.extracting_video_msg_id.as_deref() == Some(msg_id);
    let is_playing =
        cached_frame_count > 0 && state.playing_video_msg_id.as_deref() == Some(msg_id);
    let active_frame_idx = if is_playing {
        state.playing_video_frame_idx % cached_frame_count
    } else {
        0
    };
    let active_render_frame = if is_playing {
        shell.cached_inline_video_frame(msg_id, active_frame_idx)
    } else {
        None
    };
    let cached_poster = shell.cached_inline_video_poster(msg_id);
    let is_muted = state.video_muted;
    let duration_secs = asset.seconds;
    let msg_id_card = msg_id.to_string();
    let msg_id_btn = msg_id.to_string();
    let path_card_play = asset.path.clone();
    let path_btn_play = asset.path.clone();
    let frames_card_play = preview_frames.clone();
    let frames_btn_play = preview_frames;
    let poster_card_play = poster_path.clone();
    let poster_btn_play = poster_path.clone();
    let path_save = asset.path.clone();
    let play_progress_w = if is_playing && cached_frame_count > 0 {
        let ratio = (active_frame_idx + 1) as f32 / cached_frame_count as f32;
        ((vid_w - 24.0).max(60.0) * ratio).clamp(8.0, (vid_w - 24.0).max(60.0))
    } else {
        0.0
    };

    let video_surface = div()
        .id(SharedString::from(format!("media-video-surface-{msg_id}")))
        .w(px(vid_w))
        .max_w_full()
        .h(px(vid_h))
        .rounded(px(14.0))
        .overflow_hidden()
        .cursor_pointer()
        .relative()
        .bg(gpui::rgb(0x14161a))
        .border_1()
        .border_color(if is_playing { theme.accent } else { theme.line })
        .hover(|s| s.border_color(theme.line_strong))
        .on_click(cx.listener(move |this, _ev, _window, cx| {
            this.play_or_extract_inline_video(
                msg_id_card.clone(),
                path_card_play.clone(),
                frames_card_play.clone(),
                poster_card_play.clone(),
                duration_secs,
                cx,
            );
        }))
        // Synchronous pre-decoded BGRA RenderImage when playing (zero flicker), or cached/disk poster when paused
        .child(if let Some(render_frame) = active_render_frame {
            img(render_frame)
                .size_full()
                .object_fit(ObjectFit::Cover)
                .into_any_element()
        } else if let Some(poster_img) = cached_poster {
            img(poster_img)
                .size_full()
                .object_fit(ObjectFit::Cover)
                .into_any_element()
        } else if let Some(poster_file) = poster_path {
            img(std::path::PathBuf::from(poster_file))
                .size_full()
                .object_fit(ObjectFit::Cover)
                .into_any_element()
        } else {
            div()
                .size_full()
                .bg(gpui::rgb(0x16181d))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .child(
                    svg()
                        .path("icons/film.svg")
                        .size(px(28.0))
                        .text_color(gpui::rgba(0xffffff66)),
                )
                .into_any_element()
        })
        // Top crisp frosted badges: VIDEO · 9:16 · 3s + model ID
        .child(
            div()
                .absolute()
                .top(px(8.0))
                .left(px(8.0))
                .right(px(8.0))
                .flex()
                .items_center()
                .justify_between()
                .flex_wrap()
                .gap_1()
                .child(
                    div()
                        .px_2()
                        .py(px(2.0))
                        .rounded_full()
                        .bg(gpui::rgba(0x0d0e10c2))
                        .text_size(px(10.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(gpui::rgb(0xffffff))
                        .child(badge_text),
                )
                .child(
                    div()
                        .px_2()
                        .py(px(2.0))
                        .rounded_full()
                        .bg(gpui::rgba(0x0d0e10c2))
                        .text_size(px(10.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(gpui::rgb(0xe5e7eb))
                        .child(model_label),
                ),
        )
        // Center play overlay when paused (or subtle Preparing pill over poster while extracting)
        .when(!is_playing, |el| {
            el.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(if is_extracting {
                        div()
                            .px_3()
                            .py_1p5()
                            .rounded_full()
                            .bg(gpui::rgba(0x0d0e10cc))
                            .border_1()
                            .border_color(gpui::rgba(0xffffff44))
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(gpui::rgb(0xffffff))
                            .child("Preparing...")
                            .into_any_element()
                    } else {
                        div()
                            .size(px(48.0))
                            .rounded_full()
                            .bg(gpui::rgba(0x0d0e10aa))
                            .border_1()
                            .border_color(gpui::rgba(0xffffff55))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                svg()
                                    .path("icons/play.svg")
                                    .size(px(20.0))
                                    .ml(px(2.0))
                                    .text_color(gpui::rgb(0xffffff)),
                            )
                            .into_any_element()
                    }),
            )
        })
        // Bottom scrub progress & pause badge while playing inline
        .when(is_playing, |el| {
            el.child(
                div()
                    .absolute()
                    .bottom(px(8.0))
                    .left(px(8.0))
                    .right(px(8.0))
                    .p_2()
                    .rounded(px(10.0))
                    .bg(gpui::rgba(0x0d0e10b8))
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .w_full()
                            .h(px(3.5))
                            .rounded_full()
                            .bg(gpui::rgba(0xffffff33))
                            .overflow_hidden()
                            .child(
                                div()
                                    .w(px(play_progress_w))
                                    .h_full()
                                    .rounded_full()
                                    .bg(gpui::rgb(0xffffff)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .id(SharedString::from(format!("media-overlay-mute-{msg_id}")))
                                    .px_2()
                                    .py(px(2.0))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(if is_muted {
                                        gpui::rgba(0xffffff1a)
                                    } else {
                                        gpui::rgba(0xffffff29)
                                    })
                                    .hover(|s| s.bg(gpui::rgba(0xffffff38)))
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(gpui::rgb(0xffffff))
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        cx.stop_propagation();
                                        this.toggle_inline_video_mute(cx);
                                    }))
                                    .child(
                                        svg()
                                            .path(if is_muted {
                                                "icons/volume-x.svg"
                                            } else {
                                                "icons/volume-2.svg"
                                            })
                                            .size(px(11.0))
                                            .flex_shrink_0()
                                            .text_color(gpui::rgb(0xffffff)),
                                    )
                                    .child(if is_muted { "Muted" } else { "Sound" }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(gpui::rgb(0xffffff))
                                    .child(
                                        svg()
                                            .path("icons/pause.svg")
                                            .size(px(10.0))
                                            .text_color(gpui::rgb(0xffffff)),
                                    )
                                    .child("Pause"),
                            ),
                    ),
            )
        });

    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(video_surface)
        .child(
            div()
                .flex()
                .items_center()
                .flex_wrap()
                .gap_2()
                .child(
                    div()
                        .id(SharedString::from(format!("media-inline-play-{msg_id}")))
                        .px_2p5()
                        .py_1()
                        .rounded_full()
                        .cursor_pointer()
                        .bg(theme.accent)
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.accent_ink)
                        .flex()
                        .items_center()
                        .gap_1()
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.play_or_extract_inline_video(
                                msg_id_btn.clone(),
                                path_btn_play.clone(),
                                frames_btn_play.clone(),
                                poster_btn_play.clone(),
                                duration_secs,
                                cx,
                            );
                        }))
                        .child(
                            svg()
                                .path(if is_playing {
                                    "icons/pause.svg"
                                } else {
                                    "icons/play.svg"
                                })
                                .size(px(11.0))
                                .flex_shrink_0()
                                .text_color(theme.accent_ink),
                        )
                        .child(if is_extracting {
                            "Loading…"
                        } else if is_playing {
                            "Pause"
                        } else {
                            "Play"
                        }),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("media-inline-mute-{msg_id}")))
                        .px_2p5()
                        .py_1()
                        .rounded_full()
                        .cursor_pointer()
                        .bg(if is_muted {
                            theme.surface_3
                        } else {
                            theme.surface_2
                        })
                        .border_1()
                        .border_color(if is_muted {
                            theme.line_strong
                        } else {
                            theme.line
                        })
                        .hover(|s| s.bg(theme.surface_3).border_color(theme.line_strong))
                        .flex()
                        .items_center()
                        .gap_1()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.ink)
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.toggle_inline_video_mute(cx);
                        }))
                        .child(
                            svg()
                                .path(if is_muted {
                                    "icons/volume-x.svg"
                                } else {
                                    "icons/volume-2.svg"
                                })
                                .size(px(11.5))
                                .flex_shrink_0()
                                .text_color(if is_muted { theme.muted } else { theme.ink }),
                        )
                        .child(if is_muted { "Unmute" } else { "Mute" }),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("media-open-{msg_id}")))
                        .px_2p5()
                        .py_1()
                        .rounded_full()
                        .cursor_pointer()
                        .bg(theme.surface_2)
                        .border_1()
                        .border_color(theme.line)
                        .hover(|s| s.bg(theme.surface_3).border_color(theme.line_strong))
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.ink)
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.stop_inline_video_playback(cx);
                            if let Err(err) = open_target(&path_open) {
                                this.state.status_banner = Some(err);
                                cx.notify();
                            }
                        }))
                        .child("Open in Player"),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("media-save-{msg_id}")))
                        .px_2p5()
                        .py_1()
                        .rounded_full()
                        .cursor_pointer()
                        .bg(theme.canvas)
                        .border_1()
                        .border_color(theme.line)
                        .hover(|s| s.border_color(theme.line_strong))
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.ink)
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.trigger_save_media_copy(path_save.clone(), cx);
                        }))
                        .child("Save Copy"),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("media-copy-vid-{msg_id}")))
                        .px_2p5()
                        .py_1()
                        .rounded_full()
                        .cursor_pointer()
                        .bg(theme.canvas)
                        .border_1()
                        .border_color(theme.line)
                        .hover(|s| s.border_color(theme.line_strong))
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.ink)
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            let p = std::path::PathBuf::from(&path_copy);
                            match crate::clipboard_media::copy_file_to_system_clipboard(&p) {
                                Ok(()) => {
                                    this.state.status_banner =
                                        Some("Copied video to clipboard.".into());
                                }
                                Err(_) => {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        path_copy.clone(),
                                    ));
                                    this.state.status_banner =
                                        Some("Copied video path to clipboard.".into());
                                }
                            }
                            cx.notify();
                        }))
                        .child("Copy"),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("media-reveal-{msg_id}")))
                        .px_2p5()
                        .py_1()
                        .rounded_full()
                        .cursor_pointer()
                        .bg(theme.canvas)
                        .border_1()
                        .border_color(theme.line)
                        .hover(|s| s.border_color(theme.line_strong))
                        .flex()
                        .items_center()
                        .gap_1()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.soft)
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            if let Err(err) = reveal_path_in_file_manager(&path_reveal) {
                                this.state.status_banner = Some(err);
                                cx.notify();
                            }
                        }))
                        .child(
                            svg()
                                .path("icons/folder.svg")
                                .size(px(11.5))
                                .flex_shrink_0()
                                .text_color(theme.soft),
                        )
                        .child("Reveal in Finder"),
                ),
        )
        .into_any_element()
}

pub fn render_chat(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let state = &shell.state;
    let active_conv = state
        .conversations
        .iter()
        .find(|c| c.id == state.selected_conversation_id)
        .or_else(|| state.conversations.first());

    let active_group = state
        .active_group_id
        .as_deref()
        .or_else(|| active_conv.and_then(|c| c.group_id.as_deref()))
        .and_then(|gid| state.group_by_id(gid));

    let active_cw_id = active_conv
        .map(|c| c.coworker_id.as_str())
        .unwrap_or(state.selected_coworker_id.as_str());

    let active_cw = state
        .coworker_by_id(active_cw_id)
        .or_else(|| state.coworkers.first());

    let active_is_orchestrator = active_cw.is_some_and(|c| c.is_orchestrator);

    let (cw_id, cw_name, cw_desc, cw_outfit) = match active_cw {
        Some(cw) => (
            cw.id.as_str(),
            cw.name.as_str(),
            cw.responsibilities
                .first()
                .map(|s| s.as_str())
                .unwrap_or(cw.role.as_str()),
            cw.outfit_id.as_deref(),
        ),
        None => (
            ORCHESTRATOR_BOT_ID,
            ORCHESTRATOR_BOT_NAME,
            "Default orchestrator · runs tasks, spawns specialist Bots and Groups",
            Some("b01"),
        ),
    };

    let conv_id = active_conv
        .map(|c| c.id.as_str())
        .unwrap_or(state.selected_conversation_id.as_str());
    let active_bot = derive_coworker_bot_dna(&state.company, cw_id, cw_outfit);
    let active_bot_image = active_cw
        .map(|cw| image_for_coworker(&state.company, cw))
        .unwrap_or_else(|| active_bot.image());
    let active_engine_label = shell.effective_engine_label_for_conversation(conv_id);
    let picker_model_label = state.conversation_picker_model_label(conv_id);
    let active_engine_kind = state.resolved_engine_kind_for_conversation(conv_id);
    let active_model_id = state.resolved_model_id_for_conversation(conv_id);
    let active_effort_stops = supported_efforts_for(active_engine_kind, &active_model_id);
    let active_effort = state.coworker_reasoning_effort_for_conversation(conv_id);
    let active_speed_support = supported_speed_tiers_for(active_engine_kind, &active_model_id);
    let active_speed_tier = state.coworker_speed_tier_for_conversation(conv_id);
    let active_auto_approve = state.coworker_auto_approve_permissions_for_conversation(conv_id);
    let auto_approve_hint = active_engine_kind.auto_approve_flag_hint();
    let active_harness_palette =
        harness_effort_palette_for_model(active_engine_kind, &active_model_id, state.theme_mode);
    let active_placement = state.bot_device_placement(cw_id);
    let chat_device_dot = if active_placement.online {
        theme.ok_ink
    } else {
        theme.muted
    };
    let chat_device_label = if active_placement.is_cloud_vm || active_placement.is_current_device {
        active_placement.label.clone()
    } else {
        format!(
            "{} · {}",
            active_placement.label,
            active_placement.transport.short_label()
        )
    };
    let is_carrying_turn = state.thinking || server_carries_turn(&state.carried_work);
    let carried_turn_label = state
        .carried_work
        .iter()
        .find(|w| w.kind == "turn")
        .and_then(|w| w.label.clone())
        .unwrap_or_else(|| "Thinking…".into());

    let messages = state.active_messages();
    let has_draft_or_file =
        !state.composer_draft.trim().is_empty() || state.has_composer_attachment();

    // Clear per-frame text layout registry; each SelectableMessageText repopulates during prepaint.
    shell.chat_text_layouts.borrow_mut().clear();
    let selection_bg: Hsla = match state.theme_mode {
        ThemeMode::Dark => rgba(0x5ea8ff47).into(),
        ThemeMode::Light => rgba(0x5ea8ff38).into(),
    };
    let thread_copy_messages: Vec<(String, String)> = messages
        .iter()
        .map(|msg| {
            let text = sanitize_conversation_message_text(
                &msg.role,
                &msg.content,
                msg.reasoning_content.clone(),
            );
            if msg.role == "user" {
                ("You".to_string(), text)
            } else {
                let speaker = msg
                    .sender_bot_id
                    .as_deref()
                    .and_then(|sid| state.coworker_by_id(sid).map(|b| b.name.as_str()))
                    .unwrap_or(cw_name)
                    .to_string();
                (speaker, text)
            }
        })
        .collect();
    let has_copyable_thread = thread_copy_messages
        .iter()
        .any(|(_, t)| !t.trim().is_empty());
    let thread_is_copied = state.copied_message_id.as_deref() == Some("__chat_thread__");

    let message_rows: Vec<_> = messages
        .iter()
        .enumerate()
        .map(|(idx, msg)| {
            let is_user = msg.role == "user";
            let (cleaned_body, merged_reasoning) = if is_user {
                (msg.content.clone(), msg.reasoning_content.clone())
            } else {
                crate::bot_spawner::sanitize_assistant_turn_output(
                    &msg.content,
                    msg.reasoning_content.clone(),
                )
            };
            let safe_text = sanitize_markdown_links(&cleaned_body);
            let sent_files = extract_sent_files(&cleaned_body);

            let file_chips: Vec<_> = sent_files
                .into_iter()
                .enumerate()
                .map(|(fidx, file)| {
                    let file_name = file.name.clone();
                    let file_url = file.url.clone();
                    let lower_url = file_url.trim().to_ascii_lowercase();
                    let icon_path =
                        if lower_url.starts_with("https://") || lower_url.starts_with("http://") {
                            "icons/external-link.svg"
                        } else {
                            "icons/paperclip.svg"
                        };
                    div()
                        .id(SharedString::from(format!("sent-file-{}-{}", msg.id, fidx)))
                        .px_3()
                        .py_1p5()
                        .rounded_full()
                        .cursor_pointer()
                        .bg(theme.surface)
                        .border_1()
                        .border_color(theme.line_strong)
                        .hover(|s| s.bg(theme.sunk))
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.ink)
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            match validate_openable_attachment_target(&file_url) {
                                Ok(OpenTarget::WebUrl(url)) => match open_target(&url) {
                                    Ok(()) => {
                                        this.state.status_banner =
                                            Some(format!("Opened {file_name} in your browser."));
                                    }
                                    Err(err) => {
                                        this.state.status_banner =
                                            Some(format!("Could not open {file_name}: {err}"));
                                    }
                                },
                                Ok(OpenTarget::LocalFile(path)) => match open_target(&path) {
                                    Ok(()) => {
                                        this.state.status_banner =
                                            Some(format!("Opened {file_name}."));
                                    }
                                    Err(err) => {
                                        this.state.status_banner =
                                            Some(format!("Could not open {file_name}: {err}"));
                                    }
                                },
                                Err(err) => {
                                    this.state.status_banner = Some(err);
                                }
                            }
                            cx.notify();
                        }))
                        .child(svg().path(icon_path).size(px(13.0)).text_color(theme.muted))
                        .child(file.name)
                })
                .collect();

            let handoff_cards = render_handoff_cards(
                state,
                &msg.handoffs,
                &msg.id,
                theme,
                &active_harness_palette,
                cx,
            );

            if is_user {
                let valid_image_paths: Vec<&String> = msg
                    .attached_image_paths
                    .iter()
                    .filter(|p| {
                        std::path::Path::new(p)
                            .metadata()
                            .map(|m| m.len() > 0)
                            .unwrap_or(false)
                    })
                    .collect();
                let image_count = valid_image_paths.len();
                let caption_chars = safe_text.trim().chars().count();
                let bubble_max_w = user_bubble_max_width(image_count, caption_chars);
                let single_image_card = image_count == 1;
                let single_image_w = (bubble_max_w - 34.0).max(160.0);
                let single_image_h = if caption_chars <= 48 { 196.0 } else { 210.0 };

                let user_image_thumbs: Vec<AnyElement> = valid_image_paths
                    .into_iter()
                    .enumerate()
                    .map(|(img_idx, img_path)| {
                        let open_path = img_path.clone();
                        let copy_path = img_path.clone();
                        let copy_label = std::path::Path::new(img_path)
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("image")
                            .to_string();
                        div()
                            .id(SharedString::from(format!(
                                "user-attached-img-{}-{}",
                                msg.id, img_idx
                            )))
                            .relative()
                            .when(single_image_card, |el| {
                                el.w(px(single_image_w)).max_w_full().h(px(single_image_h))
                            })
                            .when(!single_image_card, |el| el.size(px(140.0)))
                            .rounded(px(10.0))
                            .overflow_hidden()
                            .cursor_pointer()
                            .bg(theme.sunk)
                            .border_1()
                            .border_color(theme.line_strong)
                            .hover(|s| s.border_color(theme.accent))
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                if let Err(err) = open_target(&open_path) {
                                    this.state.status_banner = Some(err);
                                    cx.notify();
                                }
                            }))
                            .child(
                                img(std::path::PathBuf::from(img_path))
                                    .size_full()
                                    .object_fit(ObjectFit::Cover),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!(
                                        "copy-user-img-{}-{}",
                                        msg.id, img_idx
                                    )))
                                    .absolute()
                                    .top(px(6.0))
                                    .right(px(6.0))
                                    .px_2()
                                    .py(px(2.0))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(gpui::rgba(0x0d0e10cc))
                                    .border_1()
                                    .border_color(gpui::rgba(0xffffff38))
                                    .hover(|s| s.bg(gpui::rgba(0x0d0e10f0)))
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(gpui::rgb(0xffffff))
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        cx.stop_propagation();
                                        let p = std::path::PathBuf::from(&copy_path);
                                        match crate::clipboard_media::copy_file_to_system_clipboard(
                                            &p,
                                        ) {
                                            Ok(()) => {
                                                this.state.status_banner = Some(format!(
                                                    "Copied {copy_label} to clipboard."
                                                ));
                                            }
                                            Err(_) => {
                                                cx.write_to_clipboard(ClipboardItem::new_string(
                                                    copy_path.clone(),
                                                ));
                                                this.state.status_banner =
                                                    Some(format!("Copied path for {copy_label}."));
                                            }
                                        }
                                        cx.notify();
                                    }))
                                    .child("Copy"),
                            )
                            .into_any_element()
                    })
                    .collect();
                let has_user_images = !user_image_thumbs.is_empty();
                let user_text_wrap_max_w = (bubble_max_w - 34.0).max(120.0);
                let user_reply_quote = build_reply_quote(msg, cw_name);
                let user_has_copyable_text = !safe_text.trim().is_empty();
                let user_copy_text = msg.content.clone();
                let user_msg_id_copy = msg.id.clone();
                let user_is_copied = state.copied_message_id.as_deref() == Some(msg.id.as_str());

                let user_sel_chars = shell.chat_selection.char_range_for_message(
                    conv_id,
                    idx,
                    safe_text.chars().count(),
                );

                div()
                    .w_full()
                    .min_w_0()
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div().w_full().min_w_0().flex().justify_end().child(
                            div()
                                .max_w(relative(0.86))
                                .min_w_0()
                                .flex()
                                .justify_end()
                                .child(
                                    div()
                                        .max_w(px(CHAT_USER_BUBBLE_MAX_WIDTH))
                                        .when(has_user_images, |b| b.max_w(px(bubble_max_w)))
                                        .min_w_0()
                                        .px_4()
                                        .py_3()
                                        .rounded(px(16.0))
                                        .bg(theme.surface_2)
                                        .border_1()
                                        .border_color(theme.hairline_subtle)
                                        .text_color(theme.ink)
                                        .flex()
                                        .flex_col()
                                        .gap_2()
                                        .when_some(msg.reply_to.as_ref(), |bubble, quote| {
                                            bubble.child(render_reply_quote_chip(quote, theme))
                                        })
                                        .when(!user_image_thumbs.is_empty(), |bubble| {
                                            bubble.child(
                                                div()
                                                    .flex()
                                                    .flex_wrap()
                                                    .gap_2()
                                                    .children(user_image_thumbs),
                                            )
                                        })
                                        .when(!safe_text.trim().is_empty(), |bubble| {
                                            bubble.child(
                                                div()
                                                    .max_w_full()
                                                    .cursor_text()
                                                    .text_sm()
                                                    .line_height(px(21.0))
                                                    .child(
                                                        SelectableMessageText::new(
                                                            idx,
                                                            &safe_text,
                                                            false,
                                                            true,
                                                            user_sel_chars,
                                                            theme.ink.into(),
                                                            theme.ink.into(),
                                                            theme.surface_3.into(),
                                                            selection_bg,
                                                            shell.chat_text_layouts.clone(),
                                                        )
                                                        .with_max_wrap_width(px(
                                                            user_text_wrap_max_w,
                                                        )),
                                                    ),
                                            )
                                        }),
                                ),
                        ),
                    )
                    // Subtle right-aligned vector icon Reply & Copy actions below the user bubble
                    .child({
                        let reply_tip_theme = *theme;
                        let copy_tip_theme = *theme;
                        let copy_tip_label = if user_is_copied { "Copied" } else { "Copy" };
                        let copy_icon = if user_is_copied {
                            MessageActionIcon::Check
                        } else {
                            MessageActionIcon::Copy
                        };
                        let copy_icon_color = if user_is_copied {
                            theme.ok_ink
                        } else {
                            theme.muted
                        };
                        div()
                            .w_full()
                            .flex()
                            .justify_end()
                            .items_center()
                            .gap_1()
                            .pr_1()
                            .child(
                                div()
                                    .id(SharedString::from(format!("msg-reply-{}", msg.id)))
                                    .size(px(26.0))
                                    .rounded(px(6.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .text_color(theme.muted)
                                    .hover(|s| s.bg(theme.sunk).text_color(theme.ink))
                                    .tooltip(move |_window, cx| {
                                        cx.new(|_| ActionIconTooltip {
                                            label: SharedString::from("Reply"),
                                            theme: reply_tip_theme,
                                        })
                                        .into()
                                    })
                                    .on_click(cx.listener(move |this, _ev, window, cx| {
                                        this.state.set_pending_reply(user_reply_quote.clone());
                                        let composer = this.chat_composer.clone();
                                        composer.read(cx).focus(window);
                                        cx.notify();
                                    }))
                                    .child(render_message_action_icon(
                                        MessageActionIcon::Reply,
                                        theme.muted,
                                        false,
                                    )),
                            )
                            .when(user_has_copyable_text, |row| {
                                row.child(
                                    div()
                                        .id(SharedString::from(format!("msg-copy-{}", msg.id)))
                                        .size(px(26.0))
                                        .rounded(px(6.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .bg(if user_is_copied {
                                            theme.ok_bg
                                        } else {
                                            gpui::rgba(0x00000000)
                                        })
                                        .text_color(copy_icon_color)
                                        .hover(|s| s.bg(theme.sunk).text_color(theme.ink))
                                        .tooltip(move |_window, cx| {
                                            cx.new(|_| ActionIconTooltip {
                                                label: SharedString::from(copy_tip_label),
                                                theme: copy_tip_theme,
                                            })
                                            .into()
                                        })
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                user_copy_text.clone(),
                                            ));
                                            this.mark_message_copied(user_msg_id_copy.clone(), cx);
                                        }))
                                        .child(render_message_action_icon(
                                            copy_icon,
                                            copy_icon_color,
                                            false,
                                        )),
                                )
                            })
                    })
                    .when(!handoff_cards.is_empty(), |el| {
                        el.child(div().flex().flex_col().gap_2().children(handoff_cards))
                    })
                    .into_any_element()
            } else {
                let copy_text = cleaned_body.clone();
                let msg_id_copy = msg.id.clone();
                let is_copied = state.copied_message_id.as_deref() == Some(msg.id.as_str());
                let msg_id_helpful = msg.id.clone();
                let is_helpful = state.helpful_message_ids.contains(&msg.id);
                let reply_bot_name = msg
                    .sender_bot_id
                    .as_deref()
                    .and_then(|sid| state.coworker_by_id(sid).map(|b| b.name.as_str()))
                    .unwrap_or(cw_name);
                let mut clean_msg_for_quote = msg.clone();
                clean_msg_for_quote.content = cleaned_body.clone();
                let bot_reply_quote = build_reply_quote(&clean_msg_for_quote, reply_bot_name);
                let extracted_artifacts =
                    crate::canvas_artifacts::extract_chat_artifacts(&safe_text);
                let rendered_text = extracted_artifacts.display_text.clone();
                let bot_shows_text = !rendered_text.trim().is_empty()
                    && (msg.generated_media.is_none()
                        || (!rendered_text.contains("/Users/")
                            && !rendered_text.contains(".config/eigna")));
                let bot_has_copyable_text = !cleaned_body.trim().is_empty()
                    && (bot_shows_text || !extracted_artifacts.is_empty());
                let prev_prompt = messages[..idx]
                    .iter()
                    .rev()
                    .find(|m| m.role == "user")
                    .map(|m| m.content.clone())
                    .unwrap_or_else(|| "Conversation prompt".into());
                let learn_reply = cleaned_body.clone();
                let learn_cw_id = msg
                    .sender_bot_id
                    .clone()
                    .unwrap_or_else(|| cw_id.to_string());
                let sender_bot_chip = if active_group.is_some() || msg.sender_bot_id.is_some() {
                    let s_id = msg.sender_bot_id.as_deref().unwrap_or(cw_id);
                    state
                        .coworker_by_id(s_id)
                        .map(|b| (b.name.clone(), image_for_coworker(&state.company, b)))
                } else {
                    None
                };
                let engine_badge = msg.engine_label.clone();
                let routing_receipt = msg.routing_receipt.clone();
                let thinking_trace = merged_reasoning
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(sanitize_markdown_links);
                let thinking_expanded = state.expanded_thinking_ids.contains(&msg.id);
                let msg_id_thinking = msg.id.clone();
                let learning_obs = state
                    .observation_for_message(&state.selected_conversation_id, &msg.id)
                    .cloned();
                let obs_status_chip: Option<(&'static str, gpui::Rgba, gpui::Rgba)> =
                    learning_obs.as_ref().map(|obs| {
                        if obs.skipped {
                            ("Skipped", theme.sunk, theme.muted)
                        } else if obs.accepted {
                            ("Useful · v(n+1)", theme.ok_bg, theme.ok_ink)
                        } else if obs.synced {
                            ("Synced · v(n+1)", theme.info_bg, theme.info_ink)
                        } else {
                            ("Queued for v(n+1)", theme.info_bg, theme.info_ink)
                        }
                    });

                let warming_fallback_note = state.warming_fallback_notes.get(&msg.id).cloned();
                let bot_display_chars = message_display_text(&rendered_text, true).chars().count();
                let bot_sel_chars =
                    shell
                        .chat_selection
                        .char_range_for_message(conv_id, idx, bot_display_chars);

                div()
                    .w_full()
                    .min_w_0()
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .when(
                        sender_bot_chip.is_some()
                            || routing_receipt.is_some()
                            || engine_badge.is_some()
                            || obs_status_chip.is_some(),
                        |el| {
                            let meta_pill = if let Some(receipt) = routing_receipt {
                                let is_redacted = receipt.contains("Redacted");
                                let (pill_bg, pill_ink) = if is_redacted {
                                    (theme.warn_bg, theme.warn_ink)
                                } else {
                                    (theme.ok_bg, theme.ok_ink)
                                };
                                compact_receipt_label(&receipt)
                                    .map(|label| (label, pill_bg, pill_ink))
                            } else {
                                engine_badge.map(|badge| (badge, theme.sunk, theme.muted))
                            };
                            el.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .flex_wrap()
                                    .gap_2()
                                    .when_some(sender_bot_chip, |row, (bot_name, bot_img)| {
                                        row.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .pr_1()
                                                .child(
                                                    div()
                                                        .size(px(20.0))
                                                        .flex_shrink_0()
                                                        .rounded_full()
                                                        .overflow_hidden()
                                                        .border_1()
                                                        .border_color(theme.line)
                                                        .child(
                                                            img(bot_img)
                                                                .size_full()
                                                                .rounded_full()
                                                                .object_fit(ObjectFit::Cover),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(theme.ink)
                                                        .child(bot_name),
                                                ),
                                        )
                                    })
                                    .when_some(meta_pill, |row, (label, pill_bg, pill_ink)| {
                                        row.child(
                                            div()
                                                .px_2p5()
                                                .py(px(2.0))
                                                .rounded_full()
                                                .bg(pill_bg)
                                                .text_size(px(11.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(pill_ink)
                                                .child(label),
                                        )
                                    })
                                    .when_some(
                                        obs_status_chip,
                                        |row, (obs_label, obs_bg, obs_ink)| {
                                            row.child(
                                                div()
                                                    .px_2p5()
                                                    .py(px(2.0))
                                                    .rounded_full()
                                                    .bg(obs_bg)
                                                    .text_size(px(11.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(obs_ink)
                                                    .child(obs_label),
                                            )
                                        },
                                    )
                                    .child(
                                        div()
                                            .font_family(crate::theme::ui_mono_font_family())
                                            .text_size(px(11.0))
                                            .text_color(theme.ink_faint)
                                            .child(msg.timestamp.clone()),
                                    ),
                            )
                        },
                    )
                    // Collapsible "Thinking" reasoning trace when present
                    .when_some(thinking_trace, |el, reasoning| {
                        el.child(
                            div()
                                .w_full()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .child(
                                    div().flex().items_center().child(
                                        div()
                                            .id(SharedString::from(format!(
                                                "msg-thinking-toggle-{}",
                                                msg_id_thinking
                                            )))
                                            .px_2p5()
                                            .py(px(3.0))
                                            .rounded_lg()
                                            .cursor_pointer()
                                            .bg(theme.sunk)
                                            .border_1()
                                            .border_color(theme.line)
                                            .hover(|s| {
                                                s.border_color(theme.line_strong)
                                                    .text_color(theme.ink)
                                            })
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.soft)
                                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                this.state
                                                    .toggle_thinking_expanded(&msg_id_thinking);
                                                cx.notify();
                                            }))
                                            .child(if thinking_expanded {
                                                "▾ Thinking"
                                            } else {
                                                "▸ Thinking"
                                            }),
                                    ),
                                )
                                .when(thinking_expanded, |box_el| {
                                    box_el.child(
                                        div()
                                            .w_full()
                                            .px_3p5()
                                            .py_2p5()
                                            .rounded_lg()
                                            .bg(theme.sunk)
                                            .border_l_2()
                                            .border_color(theme.line_strong)
                                            .text_xs()
                                            .line_height(px(18.0))
                                            .text_color(theme.soft)
                                            .child(reasoning),
                                    )
                                }),
                        )
                    })
                    .when_some(msg.reply_to.as_ref(), |el, quote| {
                        el.child(render_reply_quote_chip(quote, theme))
                    })
                    .when(!handoff_cards.is_empty(), |el| {
                        el.child(div().flex().flex_col().gap_2().children(handoff_cards))
                    })
                    .when_some(warming_fallback_note, |el, note| {
                        el.child(
                            div()
                                .w_full()
                                .min_w_0()
                                .px_3()
                                .py_1p5()
                                .rounded(px(10.0))
                                .bg(theme.info_bg)
                                .border_1()
                                .border_color(theme.hairline_subtle)
                                .text_xs()
                                .line_height(px(17.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.info_ink)
                                .child(note),
                        )
                    })
                    .when(bot_shows_text, |el| {
                        let blocks = parse_markdown_blocks(&rendered_text);
                        let is_single_text =
                            blocks.len() == 1 && matches!(&blocks[0], MarkdownBlock::Text(_));
                        if is_single_text {
                            el.child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .cursor_text()
                                    .text_sm()
                                    .line_height(px(22.0))
                                    .text_color(theme.ink)
                                    .child(SelectableMessageText::new(
                                        idx,
                                        &rendered_text,
                                        true,
                                        false,
                                        bot_sel_chars,
                                        theme.ink.into(),
                                        theme.info_ink.into(),
                                        theme.surface_2.into(),
                                        selection_bg,
                                        shell.chat_text_layouts.clone(),
                                    )),
                            )
                        } else {
                            let mut block_elements: Vec<AnyElement> =
                                Vec::with_capacity(blocks.len());
                            let mut char_cursor = 0usize;
                            let mut table_idx = 0usize;
                            for (b_idx, block) in blocks.into_iter().enumerate() {
                                if b_idx > 0 {
                                    // Matches `\n\n` joiner used in `message_display_text`.
                                    char_cursor += 2;
                                }
                                match block {
                                    MarkdownBlock::Text(text) => {
                                        let seg_len = parse_inline_markdown(&text)
                                            .display_text
                                            .chars()
                                            .count();
                                        let seg_sel = bot_sel_chars.and_then(|(lo, hi)| {
                                            let seg_end = char_cursor + seg_len;
                                            let ov_lo = lo.max(char_cursor);
                                            let ov_hi = hi.min(seg_end);
                                            (ov_hi > ov_lo).then_some((
                                                ov_lo - char_cursor,
                                                ov_hi - char_cursor,
                                            ))
                                        });
                                        block_elements.push(
                                            div()
                                                .w_full()
                                                .min_w_0()
                                                .cursor_text()
                                                .text_sm()
                                                .line_height(px(22.0))
                                                .text_color(theme.ink)
                                                .child(
                                                    SelectableMessageText::new(
                                                        idx,
                                                        &text,
                                                        true,
                                                        false,
                                                        seg_sel,
                                                        theme.ink.into(),
                                                        theme.info_ink.into(),
                                                        theme.surface_2.into(),
                                                        selection_bg,
                                                        shell.chat_text_layouts.clone(),
                                                    )
                                                    .with_char_offset_base(char_cursor),
                                                )
                                                .into_any_element(),
                                        );
                                        char_cursor += seg_len;
                                    }
                                    MarkdownBlock::Table(table) => {
                                        let table_len =
                                            markdown_table_plain_text(&table).chars().count();
                                        let table_selected =
                                            bot_sel_chars.is_some_and(|(lo, hi)| {
                                                let seg_end = char_cursor + table_len;
                                                hi.min(seg_end) > lo.max(char_cursor)
                                            });
                                        block_elements.push(render_markdown_table(
                                            &table,
                                            &msg.id,
                                            table_idx,
                                            theme,
                                            table_selected,
                                            selection_bg,
                                        ));
                                        table_idx += 1;
                                        char_cursor += table_len;
                                    }
                                }
                            }
                            el.child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap_3()
                                    .children(block_elements),
                            )
                        }
                    })
                    .when(!extracted_artifacts.candles.is_empty(), |el| {
                        let candle_cards: Vec<AnyElement> = extracted_artifacts
                            .candles
                            .iter()
                            .enumerate()
                            .map(|(chart_idx, spec)| {
                                crate::views::canvas::render_inline_candle_card(
                                    &msg.id, chart_idx, spec, shell, theme, cx,
                                )
                            })
                            .collect();
                        el.child(
                            div()
                                .w_full()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .children(candle_cards),
                        )
                    })
                    .when(!extracted_artifacts.documents.is_empty(), |el| {
                        el.child(crate::views::canvas::render_inline_document_canvas_strip(
                            &msg.id,
                            &extracted_artifacts.documents,
                            shell,
                            theme,
                            cx,
                        ))
                    })
                    .when_some(msg.generated_media.as_ref(), |el, asset| {
                        el.child(render_generated_media_card(
                            &msg.id, asset, shell, theme, cx,
                        ))
                    })
                    .when(!file_chips.is_empty(), |el| {
                        el.child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .gap_2()
                                .children(file_chips),
                        )
                    })
                    // Live wired minimalist vector icon buttons: Reply, Copy, Helpful, Save
                    .child({
                        let is_saved = state.is_message_saved(&msg.id, &learn_cw_id, &learn_reply);
                        let msg_id_save = msg.id.clone();
                        let tip_theme = *theme;
                        let copy_tip_label = if is_copied { "Copied" } else { "Copy" };
                        let copy_icon = if is_copied {
                            MessageActionIcon::Check
                        } else {
                            MessageActionIcon::Copy
                        };
                        let copy_icon_color = if is_copied { theme.ok_ink } else { theme.muted };
                        let helpful_icon_color = if is_helpful {
                            theme.info_ink
                        } else {
                            theme.muted
                        };
                        let save_icon_color = if is_saved {
                            theme.info_ink
                        } else {
                            theme.muted
                        };
                        let save_tip_label = if is_saved { "Saved" } else { "Save" };
                        let speak_copy_text = copy_text.clone();

                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .id(SharedString::from(format!("msg-reply-{}", msg.id)))
                                    .size(px(26.0))
                                    .rounded(px(6.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .text_color(theme.muted)
                                    .hover(|s| s.bg(theme.sunk).text_color(theme.ink))
                                    .tooltip(move |_window, cx| {
                                        cx.new(|_| ActionIconTooltip {
                                            label: SharedString::from("Reply"),
                                            theme: tip_theme,
                                        })
                                        .into()
                                    })
                                    .on_click(cx.listener(move |this, _ev, window, cx| {
                                        this.state.set_pending_reply(bot_reply_quote.clone());
                                        let composer = this.chat_composer.clone();
                                        composer.read(cx).focus(window);
                                        cx.notify();
                                    }))
                                    .child(render_message_action_icon(
                                        MessageActionIcon::Reply,
                                        theme.muted,
                                        false,
                                    )),
                            )
                            .when(bot_has_copyable_text, |row| {
                                row.child(
                                    div()
                                        .id(SharedString::from(format!("msg-copy-{}", msg.id)))
                                        .size(px(26.0))
                                        .rounded(px(6.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .bg(if is_copied {
                                            theme.ok_bg
                                        } else {
                                            gpui::rgba(0x00000000)
                                        })
                                        .text_color(copy_icon_color)
                                        .hover(|s| s.bg(theme.sunk).text_color(theme.ink))
                                        .tooltip(move |_window, cx| {
                                            cx.new(|_| ActionIconTooltip {
                                                label: SharedString::from(copy_tip_label),
                                                theme: tip_theme,
                                            })
                                            .into()
                                        })
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                copy_text.clone(),
                                            ));
                                            this.mark_message_copied(msg_id_copy.clone(), cx);
                                        }))
                                        .child(render_message_action_icon(
                                            copy_icon,
                                            copy_icon_color,
                                            false,
                                        )),
                                )
                            })
                            .when(bot_has_copyable_text, |row| {
                                let speak_state = voice_playback_state_for(
                                    &msg.id,
                                    state.speaking_message_loading_id.as_deref(),
                                    state.speaking_message_id.as_deref(),
                                );
                                let is_loading_voice = speak_state == VoicePlaybackState::Loading;
                                let is_speaking = speak_state == VoicePlaybackState::Playing;
                                let speak_msg_id = msg.id.clone();
                                let speak_bot_id = msg
                                    .sender_bot_id
                                    .clone()
                                    .unwrap_or_else(|| cw_id.to_string());
                                let speak_text = speak_copy_text.clone();
                                let speak_tip = match speak_state {
                                    VoicePlaybackState::Loading => {
                                        "Loading voice… (click to cancel)"
                                    }
                                    VoicePlaybackState::Playing => "Stop voice",
                                    VoicePlaybackState::Idle => "Play voice",
                                };
                                let speak_color = if is_loading_voice || is_speaking {
                                    theme.info_ink
                                } else {
                                    theme.muted
                                };
                                row.child(
                                    div()
                                        .id(SharedString::from(format!("msg-speak-{}", msg.id)))
                                        .when(is_loading_voice, |b| b.px_2().h(px(26.0)).gap_1())
                                        .when(!is_loading_voice, |b| b.size(px(26.0)))
                                        .rounded(px(6.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .bg(if is_loading_voice || is_speaking {
                                            theme.info_bg
                                        } else {
                                            gpui::rgba(0x00000000)
                                        })
                                        .text_color(speak_color)
                                        .hover(|s| s.bg(theme.sunk).text_color(theme.ink))
                                        .tooltip(move |_window, cx| {
                                            cx.new(|_| ActionIconTooltip {
                                                label: SharedString::from(speak_tip),
                                                theme: tip_theme,
                                            })
                                            .into()
                                        })
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            match speak_state {
                                                VoicePlaybackState::Loading
                                                | VoicePlaybackState::Playing => {
                                                    this.stop_bot_voice_playback(cx);
                                                }
                                                VoicePlaybackState::Idle => {
                                                    this.trigger_speak_assistant_message(
                                                        speak_msg_id.clone(),
                                                        speak_bot_id.clone(),
                                                        speak_text.clone(),
                                                        cx,
                                                    );
                                                }
                                            }
                                        }))
                                        .child(
                                            svg()
                                                .path(match speak_state {
                                                    VoicePlaybackState::Loading => {
                                                        "icons/refresh-cw.svg"
                                                    }
                                                    VoicePlaybackState::Playing => {
                                                        "icons/volume-x.svg"
                                                    }
                                                    VoicePlaybackState::Idle => {
                                                        "icons/volume-2.svg"
                                                    }
                                                })
                                                .size(px(14.0))
                                                .text_color(speak_color),
                                        )
                                        .when(is_loading_voice, |b| {
                                            b.child(
                                                div()
                                                    .text_size(px(10.5))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme.info_ink)
                                                    .child("Loading…"),
                                            )
                                        }),
                                )
                            })
                            .child(
                                div()
                                    .id(SharedString::from(format!("msg-helpful-{}", msg.id)))
                                    .size(px(26.0))
                                    .rounded(px(6.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .bg(if is_helpful {
                                        theme.info_bg
                                    } else {
                                        gpui::rgba(0x00000000)
                                    })
                                    .text_color(helpful_icon_color)
                                    .hover(|s| s.bg(theme.sunk).text_color(theme.ink))
                                    .tooltip(move |_window, cx| {
                                        cx.new(|_| ActionIconTooltip {
                                            label: SharedString::from("Helpful"),
                                            theme: tip_theme,
                                        })
                                        .into()
                                    })
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        let marked =
                                            this.state.toggle_helpful_message(&msg_id_helpful);
                                        this.persist_state();
                                        this.state.status_banner = Some(if marked {
                                            "Marked helpful.".into()
                                        } else {
                                            "Cleared mark.".into()
                                        });
                                        cx.notify();
                                    }))
                                    .child(render_message_action_icon(
                                        MessageActionIcon::Helpful,
                                        helpful_icon_color,
                                        is_helpful,
                                    )),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("msg-learn-{}", msg.id)))
                                    .size(px(26.0))
                                    .rounded(px(6.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .bg(if is_saved {
                                        theme.info_bg
                                    } else {
                                        gpui::rgba(0x00000000)
                                    })
                                    .text_color(save_icon_color)
                                    .hover(|s| s.bg(theme.sunk).text_color(theme.ink))
                                    .tooltip(move |_window, cx| {
                                        cx.new(|_| ActionIconTooltip {
                                            label: SharedString::from(save_tip_label),
                                            theme: tip_theme,
                                        })
                                        .into()
                                    })
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        this.state.add_to_auto_learning(
                                            &learn_cw_id,
                                            prev_prompt.clone(),
                                            learn_reply.clone(),
                                        );
                                        this.state.mark_message_saved(&msg_id_save);
                                        this.persist_state();
                                        this.state.status_banner = Some("Saved to Models.".into());
                                        cx.notify();
                                    }))
                                    .child(render_message_action_icon(
                                        MessageActionIcon::Save,
                                        save_icon_color,
                                        is_saved,
                                    )),
                            )
                            .when_some(learning_obs, |row, obs| {
                                let obs_id_useful = obs.id.clone();
                                let obs_id_skip = obs.id.clone();
                                let obs_accepted = obs.accepted && !obs.skipped;
                                let obs_skipped = obs.skipped;
                                row.child(
                                    div()
                                        .id(SharedString::from(format!(
                                            "msg-vnext-useful-{}",
                                            msg.id
                                        )))
                                        .px_2p5()
                                        .py(px(2.0))
                                        .rounded_full()
                                        .text_xs()
                                        .cursor_pointer()
                                        .bg(if obs_accepted {
                                            theme.ok_bg
                                        } else {
                                            theme.sunk
                                        })
                                        .border_1()
                                        .border_color(if obs_accepted {
                                            theme.ok_ink
                                        } else {
                                            theme.line
                                        })
                                        .text_color(if obs_accepted {
                                            theme.ok_ink
                                        } else {
                                            theme.soft
                                        })
                                        .font_weight(FontWeight::MEDIUM)
                                        .hover(|s| s.text_color(theme.ink))
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.set_learning_observation_feedback(
                                                obs_id_useful.clone(),
                                                !obs_accepted,
                                                false,
                                                cx,
                                            );
                                        }))
                                        .child(if obs_accepted {
                                            "✓ Useful for v(n+1)"
                                        } else {
                                            "Useful for v(n+1)"
                                        }),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!(
                                            "msg-vnext-skip-{}",
                                            msg.id
                                        )))
                                        .px_2()
                                        .py(px(2.0))
                                        .rounded_full()
                                        .text_xs()
                                        .cursor_pointer()
                                        .bg(if obs_skipped {
                                            theme.sunk
                                        } else {
                                            gpui::rgba(0x00000000)
                                        })
                                        .text_color(if obs_skipped {
                                            theme.ink
                                        } else {
                                            theme.muted
                                        })
                                        .hover(|s| s.bg(theme.sunk).text_color(theme.ink))
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.set_learning_observation_feedback(
                                                obs_id_skip.clone(),
                                                false,
                                                !obs_skipped,
                                                cx,
                                            );
                                        }))
                                        .child(if obs_skipped {
                                            "Skipped"
                                        } else {
                                            "Skip learning"
                                        }),
                                )
                            })
                    })
                    .into_any_element()
            }
        })
        .collect();

    let active_effort_profile = effort_animation_profile(active_effort);

    // Build anchored top-right Model + Reasoning Effort dropdown popover when open (per conversation).
    let anchored_picker_overlay: Option<AnyElement> = if state.engine_picker_open {
        let mut model_rows: Vec<AnyElement> = Vec::new();
        let (current_bound_id, current_model_override) =
            state.effective_binding_for_conversation(conv_id);
        let bound_to_external_harness = current_bound_id
            .as_deref()
            .is_some_and(|id| id != EIGNA_ACCOUNT_ENGINE_ID);

        // Build canonical Eigna model list: Eigna Base first, then all synced Company & Custom models.
        let mut eigna_entries: Vec<(String, String, EignaModelTier, String)> = Vec::new();
        let has_base_in_synced = state.models.iter().any(|m| m.id == DEFAULT_EIGNA_MODEL_ID);
        if !has_base_in_synced {
            eigna_entries.push((
                DEFAULT_EIGNA_MODEL_ID.to_string(),
                "Eigna Base".to_string(),
                EignaModelTier::Base,
                "ready".to_string(),
            ));
        }
        for m in &state.models {
            eigna_entries.push((m.id.clone(), m.name.clone(), m.tier, m.status.clone()));
        }

        let effective_eigna_id = current_model_override
            .as_deref()
            .or(state.selected_model_id.as_deref())
            .or_else(|| state.models.first().map(|m| m.id.as_str()))
            .unwrap_or(DEFAULT_EIGNA_MODEL_ID);

        for (model_id, model_name, tier, status) in eigna_entries {
            let is_active = !bound_to_external_harness && effective_eigna_id == model_id.as_str();
            let click_model_id = model_id.clone();
            let click_model_name = model_name.clone();
            let conv_for_model = conv_id.to_string();
            let tier_label = tier.label();
            let status_note = if status != "ready" {
                Some(status)
            } else {
                None
            };
            let icon_el: AnyElement = div()
                .size(px(16.0))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    svg()
                        .path(EIGNA_MARK_ICON_PATH)
                        .size(px(14.0))
                        .text_color(if is_active { theme.ok_ink } else { theme.ink }),
                )
                .into_any_element();

            let eigna_caps = state.capabilities_for_eigna_id(&model_id);
            let eigna_cap_chips = render_capability_chips(&eigna_caps, 2, theme);

            model_rows.push(
                div()
                    .id(SharedString::from(format!("picker-eigna-model-{model_id}")))
                    .px_2p5()
                    .py_2()
                    .rounded_lg()
                    .cursor_pointer()
                    .bg(if is_active {
                        theme.ok_bg
                    } else {
                        gpui::rgba(0x00000000)
                    })
                    .hover(|s| if is_active { s } else { s.bg(theme.sunk) })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2p5()
                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                        let eigna_acc_id = this
                            .state
                            .engine_accounts
                            .iter()
                            .find(|a| {
                                a.id == EIGNA_ACCOUNT_ENGINE_ID || a.kind == EngineKind::Eigna
                            })
                            .map(|a| a.id.clone());
                        this.state.set_conversation_engine(
                            &conv_for_model,
                            eigna_acc_id,
                            Some(click_model_id.clone()),
                        );
                        this.state.warming_model_id = None;
                        this.state.engine_picker_open = false;
                        this.state.effort_anim_from = None;
                        this.update_composer_placeholder(cx);
                        this.persist_state();
                        this.state.status_banner = Some(format!("Using {click_model_name}."));
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_shrink_0().child(icon_el))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(12.5))
                                            .font_weight(if is_active {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::MEDIUM
                                            })
                                            .text_color(theme.ink)
                                            .child(model_name),
                                    )
                                    .when(!eigna_cap_chips.is_empty(), |col| {
                                        col.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .flex_wrap()
                                                .gap_1()
                                                .children(eigna_cap_chips),
                                        )
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .when_some(status_note, |el, st| {
                                el.child(
                                    div()
                                        .px_1p5()
                                        .py(px(1.0))
                                        .rounded_full()
                                        .bg(theme.warn_bg)
                                        .text_size(px(10.5))
                                        .text_color(theme.warn_ink)
                                        .child(st),
                                )
                            })
                            .child(
                                div()
                                    .px_1p5()
                                    .py(px(1.0))
                                    .rounded_full()
                                    .bg(theme.sunk)
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.soft)
                                    .child(tier_label),
                            )
                            .when(is_active, |el| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ok_ink)
                                        .child("✓"),
                                )
                            }),
                    )
                    .into_any_element(),
            );
        }

        // Configured external providers grouped by connected account with official brand logo
        // and 1-click selection of ANY discovered model.
        let external_harnesses: Vec<_> = state
            .engine_accounts
            .iter()
            .filter(|a| a.id != EIGNA_ACCOUNT_ENGINE_ID)
            .collect();
        let mut harness_rows: Vec<AnyElement> = Vec::new();
        for acc in external_harnesses {
            let models = if acc.kind == EngineKind::Antigravity {
                deduplicate_antigravity_models(&acc.available_models())
            } else {
                acc.available_models()
            };
            let account_is_bound = current_bound_id.as_deref() == Some(acc.id.as_str());

            if models.is_empty() {
                let acc_id = acc.id.clone();
                let acc_label = acc.label.clone();
                let conv_for_acc = conv_id.to_string();
                let sub = acc.kind.label().to_string();

                harness_rows.push(
                    div()
                        .id(SharedString::from(format!("picker-acc-{}", acc.id)))
                        .px_2p5()
                        .py_2()
                        .rounded_lg()
                        .cursor_pointer()
                        .bg(if account_is_bound {
                            theme.ok_bg
                        } else {
                            gpui::rgba(0x00000000)
                        })
                        .hover(|s| {
                            if account_is_bound {
                                s
                            } else {
                                s.bg(theme.sunk)
                            }
                        })
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.state.set_conversation_engine(
                                &conv_for_acc,
                                Some(acc_id.clone()),
                                None,
                            );
                            this.state.engine_picker_open = false;
                            this.state.effort_anim_from = None;
                            this.persist_state();
                            this.state.status_banner = Some(format!("Using {acc_label}."));
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .size(px(22.0))
                                        .flex_shrink_0()
                                        .rounded(px(6.0))
                                        .bg(theme.surface_2)
                                        .border_1()
                                        .border_color(theme.line)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(render_harness_inline_icon(
                                            acc.kind,
                                            state.theme_mode,
                                            13.0,
                                        )),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(12.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ink)
                                                .child(acc.label.clone()),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(11.0))
                                                .text_color(theme.muted)
                                                .child(sub),
                                        ),
                                ),
                        )
                        .when(account_is_bound, |el| {
                            el.child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.ok_ink)
                                    .child("✓"),
                            )
                        })
                        .into_any_element(),
                );
                continue;
            }

            // Provider group header with official brand logo + model count
            let model_count = models.len();
            harness_rows.push(
                div()
                    .pt_2()
                    .px_2()
                    .pb_1()
                    .border_t_1()
                    .border_color(theme.hairline_subtle)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(render_harness_inline_icon(acc.kind, state.theme_mode, 13.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.soft)
                                    .child(acc.label.clone()),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme.muted)
                            .child(format!("{model_count}")),
                    )
                    .into_any_element(),
            );

            for (midx, model_id) in models.into_iter().enumerate() {
                let acc_id = acc.id.clone();
                let acc_label = acc.label.clone();
                let conv_for_model = conv_id.to_string();
                let click_model_id = model_id.clone();
                let current_override_norm = current_model_override.as_deref().map(|m| {
                    if acc.kind == EngineKind::Antigravity {
                        normalize_antigravity_base_model(m)
                    } else {
                        m.to_string()
                    }
                });
                let default_model_norm = acc.model_id.as_deref().map(|m| {
                    if acc.kind == EngineKind::Antigravity {
                        normalize_antigravity_base_model(m)
                    } else {
                        m.to_string()
                    }
                });
                let is_active = account_is_bound
                    && (current_override_norm.as_deref() == Some(model_id.as_str())
                        || (current_override_norm.is_none()
                            && default_model_norm.as_deref() == Some(model_id.as_str())));

                let model_caps = capabilities_for_model(acc.kind, &model_id);
                let cap_chips = render_capability_chips(&model_caps, 2, theme);

                harness_rows.push(
                    div()
                        .id(SharedString::from(format!(
                            "picker-acc-{}-m-{midx}",
                            acc.id
                        )))
                        .px_2p5()
                        .py_1p5()
                        .rounded_lg()
                        .cursor_pointer()
                        .bg(if is_active {
                            theme.ok_bg
                        } else {
                            gpui::rgba(0x00000000)
                        })
                        .hover(|s| if is_active { s } else { s.bg(theme.sunk) })
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.state.set_conversation_engine(
                                &conv_for_model,
                                Some(acc_id.clone()),
                                Some(click_model_id.clone()),
                            );
                            this.state.engine_picker_open = false;
                            this.state.effort_anim_from = None;
                            this.update_composer_placeholder(cx);
                            this.persist_state();
                            this.state.status_banner =
                                Some(format!("Using {acc_label} · {click_model_id}."));
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(render_harness_inline_icon(acc.kind, state.theme_mode, 14.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(12.5))
                                                .font_weight(if is_active {
                                                    FontWeight::SEMIBOLD
                                                } else {
                                                    FontWeight::MEDIUM
                                                })
                                                .text_color(theme.ink)
                                                .child(model_id),
                                        )
                                        .when(!cap_chips.is_empty(), |col| {
                                            col.child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .flex_wrap()
                                                    .gap_1()
                                                    .children(cap_chips),
                                            )
                                        }),
                                ),
                        )
                        .when(is_active, |el| {
                            el.child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.ok_ink)
                                    .child("✓"),
                            )
                        })
                        .into_any_element(),
                );
            }
        }

        // Dynamic N-stop Animated Reasoning Effort Bar (3..=6 stops per harness/model; no "Off")
        let target_pct = effort_position_in_stops(active_effort, &active_effort_stops);
        let theme_copy = *theme;
        let palette_copy = active_harness_palette;
        let stops_for_anim = active_effort_stops.clone();
        let animated_rail_layer: AnyElement = match state.effort_anim_from {
            Some(from_pct) if (from_pct - target_pct).abs() > f32::EPSILON => {
                let anim_id = ElementId::Name(SharedString::from(format!(
                    "effort-bar-glide-{}",
                    state.effort_anim_seq
                )));
                div()
                    .absolute()
                    .inset_0()
                    .with_animation(
                        anim_id,
                        Animation::new(Duration::from_millis(EFFORT_ANIM_MS))
                            .with_easing(ease_out_quint()),
                        move |el, delta| {
                            let current_pct =
                                interpolate_effort_position(from_pct, target_pct, delta);
                            apply_effort_rail_layers(
                                el,
                                current_pct,
                                theme_copy,
                                palette_copy,
                                active_engine_kind,
                                active_effort,
                                &stops_for_anim,
                            )
                        },
                    )
                    .into_any_element()
            }
            _ => apply_effort_rail_layers(
                div().absolute().inset_0(),
                target_pct,
                theme_copy,
                palette_copy,
                active_engine_kind,
                active_effort,
                &active_effort_stops,
            )
            .into_any_element(),
        };

        let stop_count = active_effort_stops.len();
        let zone_widths = effort_stop_zone_widths(stop_count, EFFORT_RAIL_WIDTH, EFFORT_THUMB_SIZE);
        let effort_zone_pairs: Vec<(ReasoningEffort, f32)> = active_effort_stops
            .iter()
            .copied()
            .zip(zone_widths)
            .collect();

        let effort_hit_zones: Vec<AnyElement> = effort_zone_pairs
            .iter()
            .copied()
            .map(|(effort, zone_w)| {
                let conv_for_effort = conv_id.to_string();
                div()
                    .id(SharedString::from(format!(
                        "picker-effort-track-{}",
                        effort.wire_value()
                    )))
                    .w(px(zone_w))
                    .h_full()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                        if this
                            .state
                            .coworker_reasoning_effort_for_conversation(&conv_for_effort)
                            != effort
                        {
                            this.state
                                .set_conversation_reasoning_effort(&conv_for_effort, effort);
                            this.persist_state();
                            cx.notify();
                        }
                    }))
                    .into_any_element()
            })
            .collect();

        let stop_label_font_px = if stop_count >= 5 { 10.5 } else { 11.0 };
        let effort_stop_labels: Vec<AnyElement> = effort_zone_pairs
            .into_iter()
            .enumerate()
            .map(|(idx, (effort, zone_w))| {
                let is_selected = active_effort == effort;
                let conv_for_effort = conv_id.to_string();
                let selected_color = active_harness_palette.badge_ink;
                let mut label_el = div()
                    .id(SharedString::from(format!(
                        "picker-effort-{}",
                        effort.wire_value()
                    )))
                    .w(px(zone_w))
                    .py_0p5()
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .whitespace_nowrap()
                    .text_size(px(stop_label_font_px))
                    .font_weight(if is_selected {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(if is_selected {
                        selected_color
                    } else {
                        theme.muted
                    })
                    .hover(|s| {
                        if is_selected {
                            s
                        } else {
                            s.text_color(theme.ink)
                        }
                    })
                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                        if this
                            .state
                            .coworker_reasoning_effort_for_conversation(&conv_for_effort)
                            != effort
                        {
                            this.state
                                .set_conversation_reasoning_effort(&conv_for_effort, effort);
                            this.persist_state();
                            cx.notify();
                        }
                    }));
                label_el = if idx == 0 {
                    label_el.justify_start()
                } else if idx + 1 == stop_count {
                    label_el.justify_end()
                } else {
                    label_el.justify_center()
                };
                label_el
                    .child(effort.short_label(stop_count))
                    .into_any_element()
            })
            .collect();

        let track_top = (EFFORT_RAIL_HEIGHT - EFFORT_TRACK_HEIGHT) / 2.0;
        let is_effort_energized = active_effort != ReasoningEffort::None;
        let active_accent = effort_accent_color(&active_harness_palette, state.theme_mode);
        let active_badge_dot =
            effort_badge_dot_color(theme, &active_harness_palette, active_effort);
        let badge_intensity = effort_intensity_factor(active_effort);
        let badge_border_color = if is_effort_energized {
            with_alpha(active_accent, 0.30 + 0.55 * badge_intensity)
        } else {
            theme.line
        };
        let badge_dot_el: AnyElement = if active_effort.rank() >= ReasoningEffort::Medium.rank() {
            if let Some(period_ms) = active_effort_profile.shimmer_period_ms {
                let badge_dot_id = ElementId::Name(SharedString::from(format!(
                    "effort-badge-dot-{active_engine_kind:?}-{}",
                    active_effort.wire_value()
                )));
                div()
                    .size(px(6.0))
                    .rounded_full()
                    .with_animation(
                        badge_dot_id,
                        Animation::new(Duration::from_millis(period_ms))
                            .repeat()
                            .with_easing(pulsating_between(0.45, 1.0)),
                        move |dot, pulse| {
                            dot.bg(with_alpha(active_accent, pulse))
                                .shadow(vec![BoxShadow {
                                    color: with_alpha(
                                        active_harness_palette.glow,
                                        active_effort_profile.glow_alpha * pulse,
                                    )
                                    .into(),
                                    offset: point(px(0.0), px(0.0)),
                                    blur_radius: px(3.5 + 3.5 * badge_intensity),
                                    spread_radius: px(0.4 + 0.8 * badge_intensity),
                                }])
                        },
                    )
                    .into_any_element()
            } else {
                div()
                    .size(px(6.0))
                    .rounded_full()
                    .bg(active_badge_dot)
                    .into_any_element()
            }
        } else {
            div()
                .size(px(6.0))
                .rounded_full()
                .bg(active_badge_dot)
                .into_any_element()
        };

        // Per-model Speed Tier section (Codex Standard/Fast/Ultrafast or Eigna Dedicated GPU Ultra-fast)
        let speed_section: Option<AnyElement> = match &active_speed_support {
            SpeedSupport::None => None,
            SpeedSupport::AlwaysUltrafastDedicated => Some(
                div()
                    .pt_2p5()
                    .border_t_1()
                    .border_color(theme.line)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(render_zap_bolts(2, 13.0, theme.ink))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.ink)
                                    .child("Ultra-fast"),
                            ),
                    )
                    .child(
                        div()
                            .px_2()
                            .py(px(2.0))
                            .rounded_full()
                            .bg(theme.sunk)
                            .border_1()
                            .border_color(theme.line)
                            .text_size(px(10.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.soft)
                            .child("Dedicated GPU"),
                    )
                    .into_any_element(),
            ),
            SpeedSupport::Selectable(tiers) => {
                let tier_pills: Vec<AnyElement> = tiers
                    .iter()
                    .copied()
                    .map(|tier| {
                        let is_selected = active_speed_tier == tier;
                        let conv_for_speed = conv_id.to_string();
                        let bolts = tier.bolt_count();
                        let bolt_color = if is_selected {
                            active_accent
                        } else {
                            theme.muted
                        };
                        div()
                            .id(SharedString::from(format!(
                                "picker-speed-{}",
                                tier.wire_value()
                            )))
                            .flex_1()
                            .py(px(5.0))
                            .px_1p5()
                            .rounded(px(7.0))
                            .cursor_pointer()
                            .bg(if is_selected {
                                active_harness_palette.badge_bg
                            } else {
                                gpui::rgba(0x00000000)
                            })
                            .border_1()
                            .border_color(if is_selected {
                                with_alpha(active_accent, 0.55)
                            } else {
                                gpui::rgba(0x00000000)
                            })
                            .hover(|s| {
                                if is_selected {
                                    s
                                } else {
                                    s.bg(theme.surface_2)
                                }
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(4.0))
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                if this
                                    .state
                                    .coworker_speed_tier_for_conversation(&conv_for_speed)
                                    != tier
                                {
                                    this.state
                                        .set_conversation_speed_tier(&conv_for_speed, tier);
                                    this.persist_state();
                                    cx.notify();
                                }
                            }))
                            .when(bolts > 0, |el| {
                                el.child(render_zap_bolts(bolts, 12.0, bolt_color))
                            })
                            .child(
                                div()
                                    .whitespace_nowrap()
                                    .text_size(px(11.0))
                                    .font_weight(if is_selected {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    })
                                    .text_color(if is_selected {
                                        active_harness_palette.badge_ink
                                    } else {
                                        theme.muted
                                    })
                                    .child(tier.label()),
                            )
                            .into_any_element()
                    })
                    .collect();

                Some(
                    div()
                        .pt_2p5()
                        .border_t_1()
                        .border_color(theme.line)
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.soft)
                                        .child("Speed"),
                                )
                                .when(active_speed_tier.bolt_count() > 0, |row| {
                                    row.child(
                                        div()
                                            .px_1p5()
                                            .py(px(1.5))
                                            .rounded_full()
                                            .bg(active_harness_palette.badge_bg)
                                            .border_1()
                                            .border_color(with_alpha(active_accent, 0.45))
                                            .flex()
                                            .items_center()
                                            .gap(px(3.0))
                                            .child(render_zap_bolts(
                                                active_speed_tier.bolt_count(),
                                                10.5,
                                                active_accent,
                                            ))
                                            .child(
                                                div()
                                                    .text_size(px(10.5))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(active_harness_palette.badge_ink)
                                                    .child(active_speed_tier.label()),
                                            ),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .w(px(EFFORT_RAIL_WIDTH))
                                .p(px(2.0))
                                .rounded(px(9.0))
                                .bg(theme.sunk)
                                .border_1()
                                .border_color(theme.line)
                                .flex()
                                .items_center()
                                .gap(px(2.0))
                                .children(tier_pills),
                        )
                        .into_any_element(),
                )
            }
        };

        let has_external_harnesses = !harness_rows.is_empty();

        Some(
            div()
                .id("chat-picker-backdrop")
                .absolute()
                .inset_0()
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.state.engine_picker_open = false;
                    this.state.effort_anim_from = None;
                    cx.notify();
                }))
                .child(
                    div()
                        .id("chat-model-effort-popover")
                        .absolute()
                        .top(px(52.0))
                        .right(px(20.0))
                        .w(px(336.0))
                        .max_w_full()
                        .p(px(12.0))
                        .rounded(px(16.0))
                        .bg(theme.surface_2)
                        .border_1()
                        .border_color(theme.line_strong)
                        .flex()
                        .flex_col()
                        .gap_3()
                        .on_click(|_ev, _window, cx| {
                            cx.stop_propagation();
                        })
                        // Models section
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .px_2()
                                        .pb_1()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.soft)
                                                .child("Models"),
                                        )
                                        .child(
                                            div()
                                                .id("picker-close-btn")
                                                .px_1p5()
                                                .cursor_pointer()
                                                .text_xs()
                                                .text_color(theme.muted)
                                                .hover(|s| s.text_color(theme.ink))
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.engine_picker_open = false;
                                                    this.state.effort_anim_from = None;
                                                    cx.notify();
                                                }))
                                                .child("×"),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("picker-models-scroll")
                                        .max_h(px(360.0))
                                        .overflow_y_scroll()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .children(model_rows)
                                        .when(has_external_harnesses, |el| {
                                            el.child(
                                                div()
                                                    .pt_2()
                                                    .px_2()
                                                    .pb_1()
                                                    .border_t_1()
                                                    .border_color(theme.line)
                                                    .text_size(px(11.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme.muted)
                                                    .child("Harnesses"),
                                            )
                                            .children(harness_rows)
                                        }),
                                ),
                        )
                        // Animated Reasoning Effort Bar: Off | Low | Medium | High
                        .child(
                            div()
                                .pt_2p5()
                                .border_t_1()
                                .border_color(theme.line)
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.soft)
                                                .child("Reasoning effort"),
                                        )
                                        .child(
                                            div()
                                                .px_2()
                                                .py(px(2.0))
                                                .rounded_full()
                                                .bg(if is_effort_energized {
                                                    active_harness_palette.badge_bg
                                                } else {
                                                    theme.sunk
                                                })
                                                .border_1()
                                                .border_color(badge_border_color)
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .child(badge_dot_el)
                                                .child(
                                                    div()
                                                        .text_size(px(11.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(if is_effort_energized {
                                                            active_harness_palette.badge_ink
                                                        } else {
                                                            theme.muted
                                                        })
                                                        .child(active_effort.label()),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .w(px(EFFORT_RAIL_WIDTH))
                                        .h(px(EFFORT_RAIL_HEIGHT))
                                        .relative()
                                        .flex()
                                        .items_center()
                                        // Recessed pill track
                                        .child(
                                            div()
                                                .absolute()
                                                .left_0()
                                                .top(px(track_top))
                                                .w_full()
                                                .h(px(EFFORT_TRACK_HEIGHT))
                                                .rounded_full()
                                                .bg(theme.sunk)
                                                .border_1()
                                                .border_color(theme.line),
                                        )
                                        // Synchronized animated fill, detents, and gliding thumb
                                        .child(animated_rail_layer)
                                        // 4 interactive click zones across the full rail
                                        .child(
                                            div()
                                                .absolute()
                                                .inset_0()
                                                .flex()
                                                .items_center()
                                                .children(effort_hit_zones),
                                        ),
                                )
                                .child(
                                    div()
                                        .w(px(EFFORT_RAIL_WIDTH))
                                        .flex()
                                        .items_center()
                                        .children(effort_stop_labels),
                                ),
                        )
                        // Per-model Speed Tier section (Codex Fast/Ultrafast or Eigna Dedicated GPU)
                        .when_some(speed_section, |el, speed| el.child(speed))
                        // Auto-approve permissions toggle for external harnesses & ACP tools
                        .child({
                            let conv_for_auto = conv_id.to_string();
                            let auto_pill_border = if active_auto_approve {
                                with_alpha(active_accent, 0.45)
                            } else {
                                theme.line
                            };
                            div()
                                .pt_2p5()
                                .border_t_1()
                                .border_color(theme.line)
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(1.0))
                                        .min_w_0()
                                        .flex_1()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.soft)
                                                .child("Auto-approve"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(10.5))
                                                .text_color(theme.muted)
                                                .truncate()
                                                .child(auto_approve_hint),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("picker-auto-approve-toggle")
                                        .flex_shrink_0()
                                        .cursor_pointer()
                                        .px_2()
                                        .py(px(2.5))
                                        .rounded_full()
                                        .bg(if active_auto_approve {
                                            active_harness_palette.badge_bg
                                        } else {
                                            theme.sunk
                                        })
                                        .border_1()
                                        .border_color(auto_pill_border)
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            let next = !this
                                                .state
                                                .coworker_auto_approve_permissions_for_conversation(
                                                    &conv_for_auto,
                                                );
                                            this.state.set_conversation_auto_approve_permissions(
                                                &conv_for_auto,
                                                next,
                                            );
                                            this.persist_state();
                                            cx.notify();
                                        }))
                                        .when(active_auto_approve, |el| {
                                            el.child(
                                                div()
                                                    .w(px(5.0))
                                                    .h(px(5.0))
                                                    .rounded_full()
                                                    .bg(active_accent),
                                            )
                                        })
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(if active_auto_approve {
                                                    active_harness_palette.badge_ink
                                                } else {
                                                    theme.muted
                                                })
                                                .child(if active_auto_approve {
                                                    "Auto"
                                                } else {
                                                    "Ask"
                                                }),
                                        ),
                                )
                        })
                        // Manage Harnesses link
                        .child(
                            div()
                                .id("picker-manage-harnesses")
                                .pt_2()
                                .px_2()
                                .border_t_1()
                                .border_color(theme.line)
                                .cursor_pointer()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.soft)
                                .hover(|s| s.text_color(theme.ink))
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.state.open_harnesses_settings();
                                    cx.notify();
                                }))
                                .child("+ Manage harnesses"),
                        ),
                )
                .into_any_element(),
        )
    } else {
        None
    };

    let header_pill_icon: AnyElement =
        render_harness_inline_icon(active_engine_kind, state.theme_mode, 15.0);

    // Header left block: Group chat (stacked avatars + clickable @member pills) OR single Bot
    let header_left: AnyElement = if let Some(group) = active_group {
        let group_members: Vec<_> = group
            .member_bot_ids
            .iter()
            .filter_map(|id| state.coworker_by_id(id))
            .collect();
        let first_img = group_members
            .first()
            .map(|m| image_for_coworker(&state.company, m));
        let second_img = group_members
            .get(1)
            .map(|m| image_for_coworker(&state.company, m));
        let member_pills: Vec<_> = group_members
            .iter()
            .map(|m| {
                let mention_str = format!("@{} ", m.name);
                let pill_label = format!("@{}", m.name);
                div()
                    .id(SharedString::from(format!("chat-group-pill-{}", m.id)))
                    .flex_shrink_0()
                    .px_2()
                    .py(px(2.0))
                    .rounded_full()
                    .cursor_pointer()
                    .bg(theme.surface_2)
                    .border_1()
                    .border_color(theme.line)
                    .hover(|s| s.bg(theme.surface_3).border_color(theme.line_strong))
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.soft)
                    .on_click(cx.listener(move |this, _ev, window, cx| {
                        this.insert_group_mention(&mention_str, window, cx);
                    }))
                    .child(pill_label)
            })
            .collect();

        div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .flex()
            .items_center()
            .flex_wrap()
            .gap_2()
            .child(
                div()
                    .relative()
                    .w(px(34.0))
                    .h(px(28.0))
                    .flex_shrink_0()
                    .when_some(first_img, |el, img_src| {
                        el.child(
                            div()
                                .absolute()
                                .left_0()
                                .top(px(2.0))
                                .size(px(22.0))
                                .rounded_full()
                                .overflow_hidden()
                                .border_1()
                                .border_color(theme.canvas)
                                .child(
                                    img(img_src)
                                        .size_full()
                                        .rounded_full()
                                        .object_fit(ObjectFit::Cover),
                                ),
                        )
                    })
                    .when_some(second_img, |el, img_src| {
                        el.child(
                            div()
                                .absolute()
                                .right_0()
                                .bottom(px(1.0))
                                .size(px(22.0))
                                .rounded_full()
                                .overflow_hidden()
                                .border_1()
                                .border_color(theme.canvas)
                                .child(
                                    img(img_src)
                                        .size_full()
                                        .rounded_full()
                                        .object_fit(ObjectFit::Cover),
                                ),
                        )
                    }),
            )
            .child(
                div()
                    .truncate()
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.ink)
                    .child(group.name.clone()),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .px_2()
                    .py(px(1.5))
                    .rounded_full()
                    .bg(theme.surface_2)
                    .border_1()
                    .border_color(theme.line)
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.muted)
                    .child(format!("{} bots", group.member_bot_ids.len())),
            )
            .children(member_pills)
            .into_any_element()
    } else {
        div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .id("chat-top-face")
                    .size(px(28.0))
                    .flex_shrink_0()
                    .rounded_full()
                    .overflow_hidden()
                    .cursor_pointer()
                    .bg(theme.sunk)
                    .border_1()
                    .border_color(theme.line)
                    .on_click({
                        let id = cw_id.to_string();
                        cx.listener(move |this, _ev, _window, cx| {
                            this.open_bot_inspector(id.clone(), cx);
                        })
                    })
                    .child(
                        img(active_bot_image.clone())
                            .size_full()
                            .rounded_full()
                            .object_fit(ObjectFit::Cover),
                    ),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(14.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.ink)
                    .child(cw_name.to_string()),
            )
            .child(
                div()
                    .id("chat-top-edit-bot")
                    .size(px(24.0))
                    .flex_shrink_0()
                    .rounded_md()
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(theme.muted)
                    .hover(|s| s.bg(theme.surface_2).text_color(theme.ink))
                    .on_click({
                        let id = cw_id.to_string();
                        cx.listener(move |this, _ev, window, cx| {
                            this.open_edit_bot_modal(id.clone(), window, cx);
                        })
                    })
                    .child(
                        svg()
                            .path("icons/pencil.svg")
                            .size(px(13.0))
                            .text_color(theme.muted),
                    ),
            )
            .when(
                active_is_orchestrator && !cw_name.to_ascii_lowercase().contains("orchestrator"),
                |el| {
                    el.child(
                        div()
                            .flex_shrink_0()
                            .px_2()
                            .py(px(1.5))
                            .rounded_full()
                            .bg(theme.info_bg)
                            .text_size(px(10.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.info_ink)
                            .child("Orchestrator"),
                    )
                },
            )
            .child(
                div()
                    .id("chat-host-device-pill")
                    .min_w_0()
                    .max_w(px(144.0))
                    .overflow_hidden()
                    .px_2()
                    .py(px(2.0))
                    .rounded_full()
                    .cursor_pointer()
                    .bg(theme.sunk)
                    .border_1()
                    .border_color(theme.line)
                    .hover(|s| s.bg(theme.raised).border_color(theme.line_strong))
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.soft)
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.state.open_right_panel(BotPanelTab::Screen);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .size(px(6.0))
                            .flex_shrink_0()
                            .rounded_full()
                            .bg(chat_device_dot),
                    )
                    .child(div().min_w_0().truncate().child(chat_device_label)),
            )
            .when(is_carrying_turn, |el| {
                el.child(
                    div()
                        .flex_shrink_0()
                        .px_2p5()
                        .py(px(2.0))
                        .rounded_full()
                        .bg(theme.warn_bg)
                        .text_color(theme.warn_ink)
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .child("Thinking"),
                )
            })
            .into_any_element()
    };

    let right_panel = if state.right_panel_open {
        Some(bot_panel::render_bot_right_panel(
            shell,
            theme,
            active_cw,
            active_group,
            conv_id,
            cx,
        ))
    } else {
        None
    };

    let right_panel_open = state.right_panel_open;
    let pane_drop_bg = with_alpha(theme.accent, 0.04);

    let center_chat_col = div()
        .id("chat-drop-zone")
        .relative()
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .drag_over::<gpui::ExternalPaths>(move |style, _, _, _| style.bg(pane_drop_bg))
        .on_drop(cx.listener(|this, paths: &gpui::ExternalPaths, _window, cx| {
            this.handle_external_paths_drop(paths, cx);
        }))
        // Top conversation header bar
        .child(
            div()
                .w_full()
                .min_w_0()
                .overflow_hidden()
                .flex_shrink_0()
                .px_3()
                .py_2p5()
                .border_b_1()
                .border_color(theme.hairline_subtle)
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(header_left)
                // Top-right [icon] <Model Name> · <Effort> ⌄ pill + Right Panel Toggle button
                .child(
                    div()
                        .flex_shrink_0()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(
                            div()
                                .id("chat-engine-selector-pill")
                                .h(px(30.0))
                                .min_w_0()
                                .px_2p5()
                                .rounded_full()
                                .overflow_hidden()
                                .cursor_pointer()
                                .bg(if state.engine_picker_open {
                                    theme.surface_3
                                } else {
                                    theme.surface_2
                                })
                                .border_1()
                                .border_color(if state.engine_picker_open {
                                    theme.line_strong
                                } else {
                                    theme.line
                                })
                                .hover(|s| s.bg(theme.surface_3).border_color(theme.line_strong))
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    let next = !this.state.engine_picker_open;
                                    this.state.engine_picker_open = next;
                                    if next {
                                        this.state.composer_plus_menu_open = false;
                                    }
                                    this.state.effort_anim_from = None;
                                    cx.notify();
                                }))
                                .child(div().flex_shrink_0().child(header_pill_icon))
                                .child(
                                    div()
                                        .min_w_0()
                                        .max_w(px(136.0))
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .child(picker_model_label),
                                )
                                .child(div().text_xs().text_color(theme.ink_faint).child("·"))
                                .when(active_effort != ReasoningEffort::None, |el| {
                                    let dot_color = effort_badge_dot_color(
                                        theme,
                                        &active_harness_palette,
                                        active_effort,
                                    );
                                    let pill_intensity = effort_intensity_factor(active_effort);
                                    let mut dot = div()
                                        .size(px(5.0))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .bg(dot_color);
                                    if active_effort_profile.glow_alpha > 0.0 {
                                        dot = dot.shadow(vec![BoxShadow {
                                            color: with_alpha(
                                                active_harness_palette.glow,
                                                active_effort_profile.glow_alpha * 0.85,
                                            )
                                            .into(),
                                            offset: point(px(0.0), px(0.0)),
                                            blur_radius: px(3.5 + 3.5 * pill_intensity),
                                            spread_radius: px(0.5),
                                        }]);
                                    }
                                    el.child(dot)
                                })
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.soft)
                                        .child(active_effort.label()),
                                )
                                .when(
                                    matches!(active_speed_support, SpeedSupport::Selectable(_))
                                        && active_speed_tier.bolt_count() > 0,
                                    |el| {
                                        el.child(render_zap_bolts(
                                            active_speed_tier.bolt_count(),
                                            11.0,
                                            effort_accent_color(
                                                &active_harness_palette,
                                                state.theme_mode,
                                            ),
                                        ))
                                    },
                                )
                                .child(div().text_xs().text_color(theme.muted).child("▾")),
                        )
                        .when(has_copyable_thread, |row| {
                            let full_thread_text =
                                format_full_conversation_text(&thread_copy_messages);
                            row.child(
                                div()
                                    .id("chat-copy-thread-btn")
                                    .h(px(28.0))
                                    .px_2()
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(if thread_is_copied {
                                        theme.ok_bg
                                    } else {
                                        theme.surface_2
                                    })
                                    .border_1()
                                    .border_color(if thread_is_copied {
                                        theme.ok_ink
                                    } else {
                                        theme.line
                                    })
                                    .hover(|s| {
                                        s.bg(theme.surface_3).border_color(theme.line_strong)
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .whitespace_nowrap()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if thread_is_copied {
                                        theme.ok_ink
                                    } else {
                                        theme.soft
                                    })
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            full_thread_text.clone(),
                                        ));
                                        this.mark_message_copied(
                                            "__chat_thread__".to_string(),
                                            cx,
                                        );
                                        this.state.status_banner =
                                            Some("Copied full conversation.".into());
                                    }))
                                    .child(if thread_is_copied {
                                        "✓ Copied"
                                    } else {
                                        "Copy chat"
                                    }),
                            )
                        })
                        .when(
                            active_group.is_none()
                                && active_cw.is_some_and(|c| {
                                    c.is_orchestrator || c.id == ORCHESTRATOR_BOT_ID
                                }),
                            |el| {
                                el.child(
                                    div()
                                        .id("chat-open-manual-forge")
                                        .px_2p5()
                                        .py_1()
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.surface_2)
                                        .border_1()
                                        .border_color(theme.line)
                                        .hover(|s| {
                                            s.bg(theme.surface_3)
                                                .border_color(theme.line_strong)
                                        })
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.state.route = crate::state::Route::Forge;
                                            cx.notify();
                                        }))
                                        .child("Manual Forge"),
                                )
                            },
                        )
                        .child(
                            div()
                                .id("chat-right-panel-toggle")
                                .size(px(30.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(if right_panel_open {
                                    theme.surface_3
                                } else {
                                    theme.surface_2
                                })
                                .border_1()
                                .border_color(if right_panel_open {
                                    theme.line_strong
                                } else {
                                    theme.line
                                })
                                .hover(|s| s.bg(theme.surface_3).border_color(theme.line_strong))
                                .flex()
                                .items_center()
                                .justify_center()
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.state.toggle_right_panel();
                                    cx.notify();
                                }))
                                .child(
                                    svg()
                                        .path("icons/panel-right.svg")
                                        .size(px(15.0))
                                        .text_color(if right_panel_open {
                                            theme.ink
                                        } else {
                                            theme.soft
                                        }),
                                ),
                        ),
                ),
        )
        // Live running turn banner with real Stop button
        .when(is_carrying_turn, |el| {
            el.child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .px_5()
                    .py_2()
                    .bg(theme.warn_bg)
                    .border_b_1()
                    .border_color(theme.line)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.warn_ink)
                            .child(format!(
                                "●  {} · {} ({})",
                                cw_name, carried_turn_label, active_engine_label
                            )),
                    )
                    .child(
                        div()
                            .id("chat-stop-turn-btn")
                            .px_3()
                            .py_1()
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.danger_bg)
                            .text_color(theme.danger_ink)
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.stop_running_turn(cx);
                            }))
                            .child("Stop"),
                    ),
            )
        })
        // Centered thread column (max 960px) with full multi-message mouse drag-to-select
        .child({
            let conv_for_down = conv_id.to_string();
            div()
                .id("chat-thread-scroll")
                .track_scroll(&shell.chat_scroll_handle)
                .track_focus(&shell.chat_selection_focus)
                .flex_1()
                .min_h_0()
                .min_w_0()
                .w_full()
                .overflow_y_scroll()
                .overflow_x_hidden()
                .flex()
                .flex_col()
                .items_center()
                .px_6()
                .py_6()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                        // Never steal focus or start chat text selection while any modal is open.
                        if this.state.has_blocking_modal_open() {
                            return;
                        }
                        // Always focus the chat thread container on click (text OR empty margin)
                        // so focus leaves the composer and Ctrl+A / Cmd+A immediately selects the
                        // conversation, and stop propagation so root click-outside does not clear.
                        this.chat_selection_focus.focus(window);
                        cx.stop_propagation();
                        let entries = this.chat_text_layouts.borrow().clone();
                        if let Some(pos) = hit_test_chat_text_position(&entries, ev.position, false)
                        {
                            let find_entry = || {
                                entries
                                    .iter()
                                    .find(|e| {
                                        e.msg_idx == pos.msg_idx
                                            && pos.char_offset >= e.char_offset_base
                                            && pos.char_offset <= e.char_offset_base + e.char_len()
                                    })
                                    .or_else(|| entries.iter().find(|e| e.msg_idx == pos.msg_idx))
                            };
                            if ev.click_count >= 3 {
                                if let Some(entry) = find_entry() {
                                    this.chat_selection.select_range(
                                        &conv_for_down,
                                        ChatTextPos {
                                            msg_idx: pos.msg_idx,
                                            char_offset: entry.char_offset_base,
                                        },
                                        ChatTextPos {
                                            msg_idx: pos.msg_idx,
                                            char_offset: entry.char_offset_base + entry.char_len(),
                                        },
                                    );
                                }
                            } else if ev.click_count == 2 {
                                if let Some(entry) = find_entry() {
                                    let local_off =
                                        pos.char_offset.saturating_sub(entry.char_offset_base);
                                    let (lo, hi) = word_char_bounds(&entry.display_text, local_off);
                                    this.chat_selection.select_range(
                                        &conv_for_down,
                                        ChatTextPos {
                                            msg_idx: pos.msg_idx,
                                            char_offset: entry.char_offset_base + lo,
                                        },
                                        ChatTextPos {
                                            msg_idx: pos.msg_idx,
                                            char_offset: entry.char_offset_base + hi,
                                        },
                                    );
                                }
                            } else {
                                this.chat_selection.start_drag(&conv_for_down, pos);
                            }
                            cx.notify();
                        } else if this.chat_selection.has_selection_for(&conv_for_down)
                            || this.chat_selection.dragging
                        {
                            this.chat_selection.clear();
                            cx.notify();
                        }
                    }),
                )
                .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _window, cx| {
                    if !this.chat_selection.dragging {
                        return;
                    }
                    if ev.pressed_button != Some(MouseButton::Left) {
                        this.chat_selection.end_drag();
                        cx.notify();
                        return;
                    }
                    let entries = this.chat_text_layouts.borrow().clone();
                    if let Some(pos) = hit_test_chat_text_position(&entries, ev.position, true) {
                        if this.chat_selection.head != Some(pos) {
                            this.chat_selection.update_drag(pos);
                            cx.notify();
                        }
                    }
                }))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, _ev: &MouseUpEvent, _window, cx| {
                        if this.chat_selection.dragging {
                            this.chat_selection.end_drag();
                            cx.notify();
                        }
                    }),
                )
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .max_w(px(CHAT_COLUMN_MAX_WIDTH))
                        .flex()
                        .flex_col()
                        .gap_6()
                        // Minimal Bot or Group intro (explicit w_full + min_w_0 + flex_shrink_0 prevents Taffy collapse)
                        .child(if let Some(group) = active_group {
                            let member_names: Vec<String> = group
                                .member_bot_ids
                                .iter()
                                .filter_map(|id| state.coworker_by_id(id).map(|c| c.name.clone()))
                                .collect();
                            let avatars: Vec<_> = group
                                .member_bot_ids
                                .iter()
                                .take(3)
                                .filter_map(|id| state.coworker_by_id(id))
                                .map(|m| {
                                    let member_img = image_for_coworker(&state.company, m);
                                    div()
                                        .size(px(40.0))
                                        .rounded_full()
                                        .overflow_hidden()
                                        .border_2()
                                        .border_color(theme.canvas)
                                        .bg(theme.sunk)
                                        .child(
                                            img(member_img)
                                                .size_full()
                                                .rounded_full()
                                                .object_fit(ObjectFit::Cover),
                                        )
                                })
                                .collect();
                            div()
                                .w_full()
                                .min_w_0()
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .gap_4()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .flex_shrink_0()
                                        .children(avatars),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .w_full()
                                                .min_w_0()
                                                .text_size(px(18.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ink)
                                                .child(group.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .w_full()
                                                .min_w_0()
                                                .text_size(px(13.0))
                                                .line_height(px(19.0))
                                                .text_color(theme.soft)
                                                .child(format!(
                                                    "{}. Type @BotName to direct a specific Bot.",
                                                    member_names.join(" · ")
                                                )),
                                        ),
                                )
                                .into_any_element()
                        } else {
                            div()
                                .w_full()
                                .min_w_0()
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .gap_4()
                                .child(
                                    div()
                                        .id("chat-hero-bot")
                                        .size(px(64.0))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .overflow_hidden()
                                        .cursor_pointer()
                                        .bg(theme.sunk)
                                        .border_2()
                                        .border_color(active_bot.accent_color())
                                        .on_click({
                                            let id = cw_id.to_string();
                                            cx.listener(move |this, _ev, _window, cx| {
                                                this.open_bot_inspector(id.clone(), cx);
                                            })
                                        })
                                        .child(
                                            img(active_bot_image)
                                                .size_full()
                                                .rounded_full()
                                                .object_fit(ObjectFit::Cover),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .w_full()
                                                .min_w_0()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .min_w_0()
                                                        .truncate()
                                                        .text_size(px(18.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(theme.ink)
                                                        .child(cw_name.to_string()),
                                                )
                                                .child(
                                                    div()
                                                        .id("chat-hero-edit-bot")
                                                        .size(px(26.0))
                                                        .flex_shrink_0()
                                                        .rounded_md()
                                                        .cursor_pointer()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .bg(theme.surface_1)
                                                        .border_1()
                                                        .border_color(theme.hairline_subtle)
                                                        .hover(|s| {
                                                            s.bg(theme.surface_2)
                                                                .border_color(theme.line_strong)
                                                        })
                                                        .on_click({
                                                            let id = cw_id.to_string();
                                                            cx.listener(
                                                                move |this, _ev, window, cx| {
                                                                    this.open_edit_bot_modal(
                                                                        id.clone(),
                                                                        window,
                                                                        cx,
                                                                    );
                                                                },
                                                            )
                                                        })
                                                        .child(
                                                            svg()
                                                                .path("icons/pencil.svg")
                                                                .size(px(13.0))
                                                                .text_color(theme.soft),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .w_full()
                                                .min_w_0()
                                                .text_size(px(13.0))
                                                .line_height(px(19.0))
                                                .text_color(theme.soft)
                                                .child(cw_desc.to_string()),
                                        ),
                                )
                                .into_any_element()
                        })
                        // Thread messages (only show setup prompt if no model connected)
                        .when(
                            message_rows.is_empty()
                                && !is_carrying_turn
                                && active_engine_label == "No harness",
                            |el| {
                                el.child(
                                    div()
                                        .p_4()
                                        .rounded(px(16.0))
                                        .bg(theme.sunk)
                                        .border_1()
                                        .border_color(theme.line)
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_3()
                                        .child(
                                            div()
                                                .text_size(px(13.0))
                                                .text_color(theme.soft)
                                                .child("Connect a harness to start."),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .id("chat-empty-open-harnesses")
                                                        .px_3p5()
                                                        .py_1p5()
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(theme.accent)
                                                        .text_color(theme.accent_ink)
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .on_click(cx.listener(
                                                            |this, _ev, _window, cx| {
                                                                this.state
                                                                    .open_harnesses_settings();
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child("Harnesses"),
                                                )
                                                .child(
                                                    div()
                                                        .id("chat-empty-open-settings")
                                                        .px_3p5()
                                                        .py_1p5()
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(theme.surface)
                                                        .border_1()
                                                        .border_color(theme.line_strong)
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.ink)
                                                        .on_click(cx.listener(
                                                            |this, _ev, _window, cx| {
                                                                this.state.open_settings(
                                                                    SettingsTab::General,
                                                                );
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child("Settings"),
                                                ),
                                        ),
                                )
                            },
                        )
                        .when(!message_rows.is_empty() || is_carrying_turn, |el| {
                            let active_skeleton: Option<ActiveMediaGeneration> = if is_carrying_turn
                            {
                                state
                                    .active_media_gen
                                    .as_ref()
                                    .filter(|gen| gen.conversation_id == conv_id)
                                    .cloned()
                                    .or_else(|| {
                                        if state.live_duplex_active {
                                            Some(ActiveMediaGeneration {
                                                conversation_id: conv_id.to_string(),
                                                skeleton_kind: AssetSkeletonKind::Audio,
                                                mode: None,
                                                size: "audio".into(),
                                                seconds: None,
                                                model_id: active_model_id.clone(),
                                                model_label: active_engine_label.clone(),
                                            })
                                        } else {
                                            None
                                        }
                                    })
                            } else {
                                None
                            };
                            let skeleton_progress = state.media_gen_progress.as_deref();
                            el.child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap_5()
                                    .children(message_rows)
                                    .when(
                                is_carrying_turn,
                                |el| {
                                    if let Some(ref active_gen) = active_skeleton {
                                        el.child(render_asset_generation_skeleton(
                                            active_gen,
                                            skeleton_progress,
                                            theme,
                                        ))
                                    } else {
                                        el.child(
                                            div()
                                                .px_4()
                                                .py_3()
                                                .rounded(px(14.0))
                                                .bg(theme.sunk)
                                                .border_1()
                                                .border_color(theme.line)
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.soft)
                                                        .child("Thinking…"),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(theme.muted)
                                                        .child(active_engine_label.clone()),
                                                ),
                                        )
                                    }
                                },
                            ))
                        })
                        // Inline Bot-Spawns-Bot proposals directly inside this conversation thread
                        .children(
                            state
                                .pending_spawn_proposals_for_conversation(
                                    &state.selected_conversation_id,
                                )
                                .into_iter()
                                .map(|proposal| {
                                    let decision = proposal.effective_decision();
                                    let is_reuse = decision.is_reuse();
                                    let harness_kind = decision.harness_kind();
                                    let badge_text = decision.badge_label();
                                    let sub_chip = match decision {
                                        SpawnDecision::UseHarnessModel {
                                            auto_connect_kind,
                                            ..
                                        } => {
                                            if auto_connect_kind.is_some() {
                                                "Auto-connects local CLI".to_string()
                                            } else {
                                                "External harness · Ready now".to_string()
                                            }
                                        }
                                        SpawnDecision::ReuseExistingModel { .. } => {
                                            "$0 extra training".to_string()
                                        }
                                        SpawnDecision::CreateNewSpecialistModel { .. } => {
                                            "Own weights · Dedicated specialist".to_string()
                                        }
                                    };
                                    let reason_text = decision.reason().to_string();
                                    let (badge_bg, badge_ink) = if is_reuse || harness_kind.is_some()
                                    {
                                        (theme.ok_bg, theme.ok_ink)
                                    } else {
                                        (theme.info_bg, theme.info_ink)
                                    };
                                    let pid_create = proposal.id.clone();
                                    let pid_switch = proposal.id.clone();
                                    let pid_dismiss = proposal.id.clone();
                                    let bot_name = proposal.proposed_name.clone();
                                    let bot_role = proposal.proposed_role.clone();
                                    let look_img = embedded_image_for(&proposal.outfit_id);

                                    div()
                                        .p_4()
                                        .rounded(px(16.0))
                                        .bg(theme.surface_1)
                                        .border_1()
                                        .border_color(theme.line_strong)
                                        .flex()
                                        .flex_col()
                                        .gap_2p5()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_2p5()
                                                        .min_w_0()
                                                        .child(
                                                            div()
                                                                .relative()
                                                                .size(px(34.0))
                                                                .flex_shrink_0()
                                                                .child(
                                                                    img(look_img)
                                                                        .size_full()
                                                                        .rounded_full()
                                                                        .object_fit(
                                                                            ObjectFit::Cover,
                                                                        ),
                                                                )
                                                                .child(render_harness_avatar_badge(
                                                                    harness_kind
                                                                        .unwrap_or(EngineKind::Eigna),
                                                                    theme,
                                                                    state.theme_mode,
                                                                    theme.surface_1,
                                                                )),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_col()
                                                                .min_w_0()
                                                                .child(
                                                                    div()
                                                                        .text_size(px(14.0))
                                                                        .font_weight(
                                                                            FontWeight::SEMIBOLD,
                                                                        )
                                                                        .text_color(theme.ink)
                                                                        .child(bot_name),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .text_color(theme.muted)
                                                                        .child(bot_role),
                                                                ),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "chat-spawn-dismiss-{}",
                                                            proposal.id
                                                        )))
                                                        .px_2()
                                                        .py(px(2.0))
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .text_xs()
                                                        .text_color(theme.muted)
                                                        .hover(|s| {
                                                            s.bg(theme.sunk).text_color(theme.ink)
                                                        })
                                                        .on_click(cx.listener(
                                                            move |this, _ev, _window, cx| {
                                                                this.state.dismiss_spawn_proposal(
                                                                    &pid_dismiss,
                                                                );
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child("×"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .flex_wrap()
                                                .gap_1p5()
                                                .child(
                                                    div()
                                                        .px_2p5()
                                                        .py(px(2.5))
                                                        .rounded_full()
                                                        .bg(badge_bg)
                                                        .flex()
                                                        .items_center()
                                                        .gap_1p5()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(badge_ink)
                                                        .child(render_harness_inline_icon(
                                                            harness_kind
                                                                .unwrap_or(EngineKind::Eigna),
                                                            state.theme_mode,
                                                            13.0,
                                                        ))
                                                        .child(badge_text),
                                                )
                                                .child(
                                                    div()
                                                        .px_2p5()
                                                        .py(px(2.5))
                                                        .rounded_full()
                                                        .bg(theme.sunk)
                                                        .text_size(px(11.0))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.soft)
                                                        .child(sub_chip),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .line_height(px(18.0))
                                                .text_color(theme.soft)
                                                .child(reason_text),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .flex_wrap()
                                                .gap_2()
                                                .pt_1()
                                                .child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "chat-spawn-create-{}",
                                                            proposal.id
                                                        )))
                                                        .px_3p5()
                                                        .py_1p5()
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(theme.accent)
                                                        .text_color(theme.accent_ink)
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .on_click(cx.listener(
                                                            move |this, _ev, window, cx| {
                                                                this.trigger_create_bot_from_proposal(
                                                                    pid_create.clone(),
                                                                    window,
                                                                    cx,
                                                                );
                                                            },
                                                        ))
                                                        .child("Create Bot"),
                                                )
                                                .child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "chat-spawn-switch-{}",
                                                            proposal.id
                                                        )))
                                                        .px_3p5()
                                                        .py_1p5()
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(theme.surface_2)
                                                        .border_1()
                                                        .border_color(theme.line_strong)
                                                        .text_color(theme.ink)
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .hover(|s| s.bg(theme.sunk))
                                                        .on_click(cx.listener(
                                                            move |this, _ev, _window, cx| {
                                                                this.state
                                                                    .toggle_spawn_proposal_choice(
                                                                        &pid_switch,
                                                                    );
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child("Switch choice"),
                                                ),
                                        )
                                }),
                        )
                        // Inline pending approvals directly inside this conversation thread (UX.3)
                        .children(
                            state
                                .pending_approvals_for_conversation(&state.selected_conversation_id)
                                .into_iter()
                                .map(|item| {
                                    let approve_id = item.id.clone();
                                    let hold_id = item.id.clone();
                                    div()
                                        .p_4()
                                        .rounded(px(16.0))
                                        .bg(theme.warn_bg)
                                        .border_1()
                                        .border_color(theme.warn_ink)
                                        .flex()
                                        .flex_col()
                                        .gap_2p5()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_2()
                                                        .child(
                                                            div()
                                                                .size(px(8.0))
                                                                .rounded_full()
                                                                .bg(theme.warn_ink),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_size(px(13.5))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(theme.ink)
                                                                .child(item.title.clone()),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .px_2()
                                                        .py(px(1.5))
                                                        .rounded_full()
                                                        .bg(theme.raised)
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.warn_ink)
                                                        .child("Approval needed"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .line_height(px(18.0))
                                                .text_color(theme.soft)
                                                .child(item.detail.clone()),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .pt_1()
                                                .child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "chat-inline-approve-{}",
                                                            item.id
                                                        )))
                                                        .px_3p5()
                                                        .py_1p5()
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(theme.accent)
                                                        .text_color(theme.accent_ink)
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .on_click(cx.listener(
                                                            move |this, _ev, _window, cx| {
                                                                apply_approval_decision(
                                                                    &mut this.state,
                                                                    &approve_id,
                                                                    true,
                                                                );
                                                                this.persist_state();
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child("Approve"),
                                                )
                                                .child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "chat-inline-hold-{}",
                                                            item.id
                                                        )))
                                                        .px_3p5()
                                                        .py_1p5()
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(theme.raised)
                                                        .border_1()
                                                        .border_color(theme.line_strong)
                                                        .text_color(theme.ink)
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .on_click(cx.listener(
                                                            move |this, _ev, _window, cx| {
                                                                apply_approval_decision(
                                                                    &mut this.state,
                                                                    &hold_id,
                                                                    false,
                                                                );
                                                                this.persist_state();
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child("Hold"),
                                                ),
                                        )
                                }),
                        ),
                )
        })
        // Floating bottom Composer pill + calm background model-waking notice + Engine Picker Popover
        .child(
            div()
                .w_full()
                .flex_shrink_0()
                .flex()
                .flex_col()
                .items_center()
                .px_6()
                .pt_1()
                .pb_5()
                .when_some(state.warming_model_id.clone(), |el, warming_id| {
                    let waking_name = state.model_display_name(&warming_id);
                    el.child(
                        div()
                            .w_full()
                            .max_w(px(CHAT_COLUMN_MAX_WIDTH))
                            .flex_shrink_0()
                            .mb_2()
                            .px_4()
                            .py_2()
                            .rounded(px(14.0))
                            .bg(theme.info_bg)
                            .border_1()
                            .border_color(theme.hairline_subtle)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .line_height(px(17.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.info_ink)
                                    .child(format!(
                                        "Answered with Eigna Base while {waking_name} wakes up in the background. Switching back automatically once ready."
                                    )),
                            )
                            .child(
                                div()
                                    .id("chat-warming-notice-dismiss")
                                    .flex_shrink_0()
                                    .px_2()
                                    .py(px(2.0))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(theme.info_ink)
                                    .hover(|s| s.bg(theme.surface_2))
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        this.state.warming_model_id = None;
                                        cx.notify();
                                    }))
                                    .child("×"),
                            ),
                    )
                })
                .child({
                    let active_caps = state.active_capabilities_for_conversation(conv_id);
                    let active_media_mode = state.effective_media_mode(&active_caps);
                    let composer_ready = if active_media_mode.is_some_and(MediaGenMode::is_video_edit) {
                        state.ref_video_b64.is_some() && state.performer_consent_confirmed
                    } else {
                        has_draft_or_file
                    };
                    let video_edit_strip = active_media_mode
                        .filter(|mode| mode.is_video_edit())
                        .map(|_| render_video_edit_strip("chat", state, theme, cx));
                    let compact_mode_chip = active_media_mode.map(|mode| {
                        render_compact_active_mode_chip(
                            "chat",
                            &active_caps,
                            mode,
                            state,
                            theme,
                            cx,
                        )
                    });
                    let plus_btn = render_composer_plus_button(
                        "chat",
                        state.composer_plus_menu_open,
                        theme,
                        cx,
                    );
                    let mic_btn = render_dictate_mic_button(
                        "chat",
                        state.voice_dictation_active,
                        theme,
                        cx,
                    );
                    let duplex_active = state.duplex_voice_active || state.live_duplex_active;
                    let duplex_talk_btn = Some(render_duplex_eigna_talk_button(
                        "chat",
                        duplex_active,
                        theme,
                        cx,
                    ));
                    let active_voice_label = state.coworker_voice_display_name(cw_id);
                    let duplex_muted = state.duplex_voice_muted;
                    let active_duplex_banner: Option<AnyElement> =
                        state.duplex_voice_active.then(|| {
                            let wave_ink = theme.ok_ink;
                            let wave_mark = div().flex().items_center().justify_center().with_animation(
                                ElementId::Name(SharedString::from("chat-duplex-banner-wave")),
                                Animation::new(Duration::from_millis(760)).repeat(),
                                move |slot, delta| {
                                    let frame_count = EIGNA_VOICE_FRAME_PATHS.len();
                                    let frame_idx =
                                        ((delta * frame_count as f32) as usize) % frame_count;
                                    slot.child(
                                        svg()
                                            .path(EIGNA_VOICE_FRAME_PATHS[frame_idx])
                                            .w(px(12.0))
                                            .h(px(18.0))
                                            .text_color(wave_ink),
                                    )
                                },
                            );
                            div()
                                .w_full()
                                .mb_2()
                                .px_3p5()
                                .py_2()
                                .rounded(px(14.0))
                                .bg(theme.surface_2)
                                .border_1()
                                .border_color(theme.ok_ink)
                                .flex()
                                .items_center()
                                .justify_between()
                                .flex_wrap()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2p5()
                                        .child(wave_mark)
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ink)
                                                .child("Duplex Voice live"),
                                        )
                                        .child(
                                            div()
                                                .id("chat-duplex-voice-pill")
                                                .px_2p5()
                                                .py(px(2.5))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(theme.ok_bg)
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ok_ink)
                                                .on_click(cx.listener(
                                                    |this, _ev, _window, cx| {
                                                        this.state.route =
                                                            crate::state::Route::Settings;
                                                        this.state.settings_tab =
                                                            SettingsTab::Voices;
                                                        this.trigger_refresh_bot_voices(cx);
                                                        cx.notify();
                                                    },
                                                ))
                                                .child(format!("Speaking as: {active_voice_label}")),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .id("chat-duplex-mute-btn")
                                                .px_2p5()
                                                .py(px(4.0))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(theme.surface_1)
                                                .border_1()
                                                .border_color(theme.line_strong)
                                                .hover(|s| s.bg(theme.surface_3))
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ink)
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.duplex_voice_muted =
                                                        !this.state.duplex_voice_muted;
                                                    if this.state.duplex_voice_muted {
                                                        this.stop_bot_voice_playback(cx);
                                                    } else {
                                                        cx.notify();
                                                    }
                                                }))
                                                .child(
                                                    svg()
                                                        .path(if duplex_muted {
                                                            "icons/volume-x.svg"
                                                        } else {
                                                            "icons/volume-2.svg"
                                                        })
                                                        .size(px(12.5))
                                                        .text_color(theme.soft),
                                                )
                                                .child(if duplex_muted { "Muted" } else { "Mute" }),
                                        )
                                        .child(
                                            div()
                                                .id("chat-duplex-stop-btn")
                                                .px_2p5()
                                                .py(px(4.0))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(theme.danger_bg)
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.danger_ink)
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.stop_duplex_voice_mode(cx);
                                                }))
                                                .child("Stop"),
                                        ),
                                )
                                .into_any_element()
                        });

                    // Compact `/` Slash-Command & Skill Autocomplete Palette above the composer
                    let slash_draft_text = shell.chat_composer.read(cx).text().to_string();
                    let slash_palette: Option<AnyElement> =
                        if slash_draft_text.trim_start().starts_with('/') {
                            let inherit_host = active_cw.map(|c| c.inherit_host_skills).unwrap_or(true);
                            let bound_harness_kind = state
                                .coworker_engine_bindings
                                .iter()
                                .find(|b| b.agent_id == cw_id)
                                .and_then(|b| b.engine_account_id.as_deref())
                                .and_then(|aid| state.engine_accounts.iter().find(|a| a.id == aid))
                                .map(|acc| acc.kind);
                            let cap_snap = crate::bot_skills::ensure_bot_capability_dirs_for_bot(cw_id)
                                .ok()
                                .map(|dirs| {
                                    crate::bot_skills::discover_bot_capabilities(
                                        &dirs.workspace_dir,
                                        bound_harness_kind,
                                        inherit_host,
                                    )
                                })
                                .unwrap_or_default();
                            let matches = crate::bot_skills::filter_slash_capabilities(
                                &cap_snap,
                                &slash_draft_text,
                                7,
                            );
                            if matches.is_empty() {
                                None
                            } else {
                                let selected_idx = state
                                    .slash_palette_selected_idx
                                    .min(matches.len().saturating_sub(1));
                                let rows: Vec<AnyElement> = matches
                                    .into_iter()
                                    .enumerate()
                                    .map(|(i, cap)| {
                                        let is_sel = i == selected_idx;
                                        let trigger_insert = format!("{} ", cap.slash_trigger);
                                        let badge = cap.scope.badge_label();
                                        let is_bot = cap.scope.is_bot_owned();
                                        div()
                                            .id(SharedString::from(format!(
                                                "slash-cap-item-{i}-{}",
                                                cap.slug
                                            )))
                                            .w_full()
                                            .px_3()
                                            .py(px(6.5))
                                            .rounded(px(9.0))
                                            .cursor_pointer()
                                            .bg(if is_sel {
                                                theme.surface_3
                                            } else {
                                                gpui::rgba(0x00000000)
                                            })
                                            .hover(|s| s.bg(theme.surface_3))
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_2p5()
                                            .on_click(cx.listener(
                                                move |this, _ev, window, cx| {
                                                    this.chat_composer.update(cx, |input, cx| {
                                                        input.set_text(trigger_insert.clone(), cx);
                                                    });
                                                    let composer = this.chat_composer.clone();
                                                    composer.read(cx).focus(window);
                                                    this.state.slash_palette_selected_idx = 0;
                                                    cx.notify();
                                                },
                                            ))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .min_w_0()
                                                    .flex_1()
                                                    .child(
                                                        div()
                                                            .flex_shrink_0()
                                                            .font_family(
                                                                crate::theme::ui_mono_font_family(),
                                                            )
                                                            .text_xs()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(theme.ink)
                                                            .child(cap.slash_trigger),
                                                    )
                                                    .child(
                                                        div()
                                                            .min_w_0()
                                                            .flex_1()
                                                            .truncate()
                                                            .text_xs()
                                                            .text_color(theme.soft)
                                                            .child(if cap.description.is_empty() {
                                                                cap.title
                                                            } else {
                                                                cap.description
                                                            }),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex_shrink_0()
                                                    .px_2()
                                                    .py(px(1.5))
                                                    .rounded_full()
                                                    .bg(if is_bot {
                                                        theme.info_bg
                                                    } else {
                                                        theme.sunk
                                                    })
                                                    .text_size(px(10.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(if is_bot {
                                                        theme.info_ink
                                                    } else {
                                                        theme.muted
                                                    })
                                                    .child(badge),
                                            )
                                            .into_any_element()
                                    })
                                    .collect();
                                Some(
                                    div()
                                        .w_full()
                                        .mb_2()
                                        .p_2()
                                        .rounded(px(14.0))
                                        .bg(theme.surface_2)
                                        .border_1()
                                        .border_color(theme.line_strong)
                                        .shadow_md()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .px_2p5()
                                                .py_1()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .text_size(px(10.5))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(theme.muted)
                                                        .child("Commands & Skills"),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(10.0))
                                                        .text_color(theme.muted)
                                                        .child("Click or press Enter"),
                                                ),
                                        )
                                        .children(rows)
                                        .into_any_element(),
                                )
                            }
                        } else {
                            None
                        };
                    let capabilities_caption = render_model_capabilities_caption(
                        &active_caps,
                        theme,
                        CHAT_COLUMN_MAX_WIDTH,
                    );
                    let attachment_preview = render_composer_attachment_preview(
                        "chat",
                        state,
                        active_media_mode,
                        theme,
                        cx,
                    );
                    let composer_reply_bar = render_composer_reply_bar(state, theme, cx);
                    let progress_note = is_carrying_turn
                        .then(|| state.media_gen_progress.clone())
                        .flatten();
                    let composer_notice = state.composer_notice.clone();
                    let drop_accent = theme.accent;
                    let drop_bg = theme.surface_3;

                    let send_circle = div()
                        .id("chat-send-circle")
                        .size(px(34.0))
                        .flex_shrink_0()
                        .rounded_full()
                        .cursor_pointer()
                        .bg(if composer_ready {
                            theme.accent
                        } else {
                            theme.sunk
                        })
                        .text_color(if composer_ready {
                            theme.accent_ink
                        } else {
                            theme.muted
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            let draft = this
                                .chat_composer
                                .read(cx)
                                .text()
                                .to_string();
                            this.send_chat_message(draft, cx);
                        }))
                        .child("↑");

                    div()
                        .w_full()
                        .max_w(px(CHAT_COLUMN_MAX_WIDTH))
                        .min_w_0()
                        .flex_shrink_0()
                        .flex()
                        .flex_col()
                        .items_center()
                        .when_some(slash_palette, |el, palette| el.child(palette))
                        .when_some(active_duplex_banner, |el, banner| el.child(banner))
                        .child(
                            div()
                                .id("chat-composer-card")
                                .w_full()
                                .min_w_0()
                                .flex_shrink_0()
                                .px_4()
                                .py_3p5()
                                .rounded(px(22.0))
                                .bg(theme.surface_2)
                                .border_1()
                                .border_color(theme.line)
                                .hover(|s| s.border_color(theme.line_strong))
                                .drag_over::<gpui::ExternalPaths>(move |style, _, _, _| {
                                    style.border_color(drop_accent).bg(drop_bg)
                                })
                                .on_drop(cx.listener(
                                    |this, paths: &gpui::ExternalPaths, _window, cx| {
                                        this.handle_external_paths_drop(paths, cx);
                                    },
                                ))
                                .flex()
                                .flex_col()
                                .gap_2p5()
                                .when_some(composer_notice, |el, notice| {
                                    el.child(
                                        div()
                                            .flex_shrink_0()
                                            .px_3()
                                            .py_1p5()
                                            .rounded(px(10.0))
                                            .bg(theme.warn_bg)
                                            .border_1()
                                            .border_color(theme.line)
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .text_xs()
                                                    .text_color(theme.warn_ink)
                                                    .child(notice),
                                            )
                                            .child(
                                                div()
                                                    .id("chat-dismiss-composer-notice")
                                                    .px_1p5()
                                                    .cursor_pointer()
                                                    .text_xs()
                                                    .text_color(theme.warn_ink)
                                                    .on_click(cx.listener(
                                                        |this, _ev, _window, cx| {
                                                            this.state.composer_notice = None;
                                                            cx.notify();
                                                        },
                                                    ))
                                                    .child("×"),
                                            ),
                                    )
                                })
                                .when_some(composer_reply_bar, |el, bar| el.child(bar))
                                .when_some(video_edit_strip, |el, strip| el.child(strip))
                                .when_some(attachment_preview, |el, preview| el.child(preview))
                                .child(shell.chat_composer.clone())
                                .child(
                                    div()
                                        .w_full()
                                        .min_w_0()
                                        .flex_shrink_0()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .child(plus_btn)
                                                .when_some(compact_mode_chip, |row, chip| {
                                                    row.child(chip)
                                                }),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .when_some(progress_note, |row, note| {
                                                    row.child(
                                                        div()
                                                            .px_2()
                                                            .py(px(2.0))
                                                            .rounded_full()
                                                            .bg(theme.info_bg)
                                                            .text_size(px(10.5))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(theme.info_ink)
                                                            .child(note),
                                                    )
                                                })
                                                .child(mic_btn)
                                                .child(if is_carrying_turn {
                                                    div()
                                                        .id("chat-composer-stop")
                                                        .px_3()
                                                        .py_1p5()
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(theme.danger_bg)
                                                        .text_color(theme.danger_ink)
                                                        .text_xs()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .on_click(cx.listener(
                                                            |this, _ev, _window, cx| {
                                                                this.stop_running_turn(cx);
                                                            },
                                                        ))
                                                        .child("Stop")
                                                        .into_any_element()
                                                } else if let Some(talk_btn) = duplex_talk_btn {
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_1p5()
                                                        .when(composer_ready, |row| {
                                                            row.child(send_circle)
                                                        })
                                                        .child(talk_btn)
                                                        .into_any_element()
                                                } else {
                                                    send_circle.into_any_element()
                                                }),
                                        ),
                                ),
                        )
                        .child(capabilities_caption)
                }),
        )
        // Floating composer `+` popover menu (anchored above the composer)
        .when(state.composer_plus_menu_open, |el| {
            let active_caps = state.active_capabilities_for_conversation(conv_id);
            let active_media_mode = state.effective_media_mode(&active_caps);
            el.child(render_composer_plus_menu_overlay(
                "chat",
                &active_caps,
                active_media_mode,
                state,
                theme,
                ComposerPlusAnchor::AboveChatComposer,
                Some(cw_id.to_string()),
                active_group.is_none() && active_is_orchestrator,
                cx,
            ))
        })
        // Floating anchored top-right Model + Effort dropdown popover
        .when_some(anchored_picker_overlay, |el, overlay| el.child(overlay));

    div()
        .size_full()
        .flex()
        .flex_row()
        .overflow_hidden()
        .child(center_chat_col)
        .when_some(right_panel, |el, panel| el.child(panel))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::ModelItem;
    use crate::state::AppState;

    #[test]
    fn select_conversation_updates_selection_and_coworker() {
        let mut state = AppState::bootstrap();
        let conv2 = state.create_conversation("cw-coding", Some("Debug build".into()));
        assert!(select_conversation(&mut state, &conv2));
        assert_eq!(state.selected_conversation_id, conv2);
        assert_eq!(state.selected_coworker_id, "cw-coding");
        assert!(!select_conversation(&mut state, "does-not-exist"));
    }

    #[test]
    fn append_user_message_adds_message_and_updates_conversation_title() {
        let mut state = AppState::bootstrap();
        assert!(append_user_message(&mut state, "   ").is_none());
        let added = append_user_message(&mut state, "  Check release readiness  ").unwrap();
        assert_eq!(added.role, "user");
        assert_eq!(added.content, "Check release readiness");
        assert_eq!(state.active_messages().len(), 1);
        assert_eq!(state.conversations[0].title, "Check release readiness");
    }

    #[test]
    fn composer_metadata_counts_enabled_plugins_and_resolves_synced_model() {
        let mut state = AppState::bootstrap();
        assert_eq!(active_plugins_count(&state), 0);
        assert_eq!(active_model_label(&state), "Standalone");

        state.models.push(ModelItem {
            id: "mod-coding".into(),
            name: "Eigna Coding".into(),
            kind: "coding".into(),
            status: "ready".into(),
            version: "v2.0.0".into(),
            auto_learning_units: 0,
            auto_learning_target: 100,
            tier: crate::api::EignaModelTier::Company,
            business: Some("coding".into()),
            variant: None,
            pack_kind: None,
            readiness: Some("ready".into()),
            missing: Vec::new(),
            serving_state: None,
            protocol_uri: None,
            capabilities: None,
            hardware: None,
            base_models: Vec::new(),
        });
        assert_eq!(active_model_label(&state), "Eigna Coding · v2.0.0");
    }

    #[test]
    fn sending_starts_thinking_and_stop_active_turn_clears_it() {
        let mut state = AppState::bootstrap();
        append_user_message(&mut state, "Summarize status").unwrap();
        assert!(state.thinking);
        assert!(server_carries_turn(&state.carried_work));

        stop_active_turn(&mut state);
        assert!(!state.thinking);
        assert!(state.carried_work.is_empty());
    }

    #[test]
    fn compact_receipt_label_condenses_verbose_routing_receipts() {
        assert_eq!(
            compact_receipt_label(
                "Auto Router -> Markets Specialist · Local MCP · 0 bytes sent to external LLMs"
            ),
            Some("Private · Markets".into())
        );
        assert_eq!(
            compact_receipt_label("Copilot Fusion -> Redacted 2 sensitive items locally"),
            Some("Shielded · Redacted".into())
        );
        assert_eq!(
            compact_receipt_label("Eigna-Only -> Local Model · Zero external LLMs · Offline safe"),
            None
        );
        assert_eq!(compact_receipt_label("Private · Local"), None);
        assert_eq!(
            compact_receipt_label("Privacy Shield · Blocked Restricted (PHI) · 0 bytes sent"),
            Some("Blocked · Private".into())
        );
        assert_eq!(
            compact_receipt_label("ACP · eigna://bot/cw-coding · 318 ms"),
            Some("ACP · eigna://".into())
        );
        assert_eq!(
            compact_receipt_label("ACP · Cloud microVM · eigna://bot/cw-cloud-1"),
            Some("ACP · Cloud microVM · eigna://".into())
        );
        assert_eq!(
            compact_receipt_label("ACP · stdio · 520 ms"),
            Some("ACP · stdio".into())
        );
    }

    #[test]
    fn animated_effort_bar_geometry_and_harness_palette_stay_within_bounds() {
        let thumb_travel = EFFORT_RAIL_WIDTH - EFFORT_THUMB_SIZE;

        // Verify exact dynamic geometry across 3, 4, 5, and 6 stops (sum == EFFORT_RAIL_WIDTH).
        let scales = [
            supported_efforts_for(EngineKind::Eigna, "eigna-base"),
            supported_efforts_for(EngineKind::Antigravity, "gemini-4-neon"),
            supported_efforts_for(EngineKind::ClaudeCode, "opus"),
            supported_efforts_for(EngineKind::Codex, "gpt-6.2-sol"),
        ];
        assert_eq!(
            scales.iter().map(Vec::len).collect::<Vec<_>>(),
            vec![3, 4, 5, 6]
        );

        for stops in &scales {
            let widths = effort_stop_zone_widths(stops.len(), EFFORT_RAIL_WIDTH, EFFORT_THUMB_SIZE);
            assert_eq!(widths.len(), stops.len());
            let total_w: f32 = widths.iter().sum();
            assert!(
                (total_w - EFFORT_RAIL_WIDTH).abs() < 1e-4,
                "zone widths for {} stops must sum to {EFFORT_RAIL_WIDTH}, got {total_w}",
                stops.len()
            );
            assert!(
                widths.iter().all(|&w| w > 30.0),
                "every stop column must have comfortable hit width"
            );

            for &stop in stops {
                let pct = effort_position_in_stops(stop, stops);
                let thumb_left = pct * thumb_travel;
                let thumb_right = thumb_left + EFFORT_THUMB_SIZE;
                let fill_width = pct * EFFORT_RAIL_WIDTH;
                assert!(thumb_left >= 0.0 && thumb_right <= EFFORT_RAIL_WIDTH);
                assert!(
                    fill_width >= thumb_left - 1e-4 && fill_width <= thumb_right + 1e-4,
                    "fill right ({fill_width}) should stay cleanly inside thumb bounds [{thumb_left}, {thumb_right}]"
                );
            }
        }

        // Harness fill and badge colors track active engine brand hues in both Light and Dark modes.
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            let theme = EignaBotsTheme::for_mode(mode);
            for kind in EngineKind::ALL {
                let palette = crate::theme::harness_effort_palette(kind, mode);
                let off_fill = effort_fill_color(&palette, ReasoningEffort::None, 0.0);
                let low_fill = effort_fill_color(&palette, ReasoningEffort::Low, 0.0);
                let med_fill = effort_fill_color(&palette, ReasoningEffort::Medium, 0.25);
                let high_fill = effort_fill_color(&palette, ReasoningEffort::High, 0.5);
                let xhigh_fill = effort_fill_color(&palette, ReasoningEffort::XHigh, 0.75);
                let max_fill = effort_fill_color(&palette, ReasoningEffort::Max, 0.85);
                let ultra_fill = effort_fill_color(&palette, ReasoningEffort::Ultra, 1.0);
                assert!((off_fill.a).abs() < 1e-6);
                assert!(low_fill.a > off_fill.a && low_fill.a < med_fill.a);
                assert!(med_fill.a < high_fill.a && high_fill.a < xhigh_fill.a);
                assert!(xhigh_fill.a < max_fill.a && (max_fill.a - 1.0).abs() < 1e-6);
                assert!((ultra_fill.a - 1.0).abs() < 1e-6);
                assert!((ultra_fill.r - palette.primary.r).abs() < 1e-6);
                assert!((ultra_fill.g - palette.primary.g).abs() < 1e-6);
                assert!((ultra_fill.b - palette.primary.b).abs() < 1e-6);
                assert_eq!(
                    effort_badge_dot_color(&theme, &palette, ReasoningEffort::None),
                    theme.ink_faint
                );
                let expected_accent = effort_accent_color(&palette, mode);
                assert_eq!(
                    effort_badge_dot_color(&theme, &palette, ReasoningEffort::High),
                    expected_accent
                );
                assert_eq!(
                    effort_badge_dot_color(&theme, &palette, ReasoningEffort::Ultra),
                    expected_accent
                );
            }
        }
    }

    #[test]
    fn effort_animation_profile_scales_intensity_and_cadence_strictly_with_effort() {
        let off = effort_animation_profile(ReasoningEffort::None);
        let low = effort_animation_profile(ReasoningEffort::Low);
        let med = effort_animation_profile(ReasoningEffort::Medium);
        let high = effort_animation_profile(ReasoningEffort::High);
        let xhigh = effort_animation_profile(ReasoningEffort::XHigh);
        let max = effort_animation_profile(ReasoningEffort::Max);
        let ultra = effort_animation_profile(ReasoningEffort::Ultra);

        // Off is completely calm and still.
        assert_eq!(off.shimmer_period_ms, None);
        assert_eq!(off.fill_alpha, 0.0);
        assert_eq!(off.shimmer_alpha, 0.0);
        assert_eq!(off.glow_alpha, 0.0);

        // Fill, shimmer, and glow alphas scale strictly across all 7 levels.
        assert!(off.fill_alpha < low.fill_alpha);
        assert!(low.fill_alpha < med.fill_alpha);
        assert!(med.fill_alpha < high.fill_alpha);
        assert!(high.fill_alpha < xhigh.fill_alpha);
        assert!(xhigh.fill_alpha < max.fill_alpha);
        assert!((max.fill_alpha - 1.0).abs() < 1e-6);
        assert!((ultra.fill_alpha - 1.0).abs() < 1e-6);

        assert!(off.shimmer_alpha < low.shimmer_alpha);
        assert!(low.shimmer_alpha < med.shimmer_alpha);
        assert!(med.shimmer_alpha < high.shimmer_alpha);
        assert!(high.shimmer_alpha < xhigh.shimmer_alpha);
        assert!(xhigh.shimmer_alpha < max.shimmer_alpha);
        assert!(max.shimmer_alpha < ultra.shimmer_alpha);

        assert!(off.glow_alpha < low.glow_alpha);
        assert!(low.glow_alpha < med.glow_alpha);
        assert!(med.glow_alpha < high.glow_alpha);
        assert!(high.glow_alpha < xhigh.glow_alpha);
        assert!(xhigh.glow_alpha < max.glow_alpha);
        assert!(max.glow_alpha < ultra.glow_alpha);

        // Shimmer period strictly shortens (faster sweep) Low -> Ultra.
        let periods = [
            low.shimmer_period_ms.unwrap(),
            med.shimmer_period_ms.unwrap(),
            high.shimmer_period_ms.unwrap(),
            xhigh.shimmer_period_ms.unwrap(),
            max.shimmer_period_ms.unwrap(),
            ultra.shimmer_period_ms.unwrap(),
        ];
        assert_eq!(periods, [2600, 1850, 1250, 920, 740, 580]);
        for pair in periods.windows(2) {
            assert!(pair[0] > pair[1]);
        }

        // Track thickness scales monotonically and stays well below thumb diameter.
        assert!(off.track_height_px <= low.track_height_px);
        assert!(low.track_height_px < med.track_height_px);
        assert!(med.track_height_px < high.track_height_px);
        assert!(high.track_height_px < xhigh.track_height_px);
        assert!(xhigh.track_height_px < max.track_height_px);
        assert!(max.track_height_px < ultra.track_height_px);
        assert!(ultra.track_height_px < EFFORT_THUMB_SIZE);
    }

    #[test]
    fn shimmer_offset_sweeps_from_off_left_edge_to_past_right_edge() {
        let fill_w = 206.0;
        let shimmer_w = 64.0;

        let start = shimmer_offset_px(fill_w, shimmer_w, 0.0);
        let mid = shimmer_offset_px(fill_w, shimmer_w, 0.5);
        let end = shimmer_offset_px(fill_w, shimmer_w, 1.0);

        // Starts completely off left edge (right edge at 0).
        assert!((start + shimmer_w).abs() < 1e-5);
        // Strictly progresses left-to-right.
        assert!(start < mid && mid < end);
        // Exits completely past right edge (left edge >= fill_w).
        assert!(end >= fill_w);
        assert!((end - (fill_w + shimmer_w)).abs() < 1e-5);

        // Out-of-range deltas clamp safely to start/end.
        assert_eq!(shimmer_offset_px(fill_w, shimmer_w, -0.4), start);
        assert_eq!(shimmer_offset_px(fill_w, shimmer_w, 1.8), end);
    }

    #[test]
    fn clears_media_gen_progress_unconditionally_on_stop_error_and_conversation_switch() {
        let mut state = AppState::bootstrap();
        let conv1 = state.selected_conversation_id.clone();
        let conv2 = state.create_conversation("cw-general", Some("Second thread".into()));
        assert!(select_conversation(&mut state, &conv1));

        state.thinking = true;
        state.media_gen_progress = Some("Generating video... 96%".into());
        state.active_media_gen = Some(ActiveMediaGeneration {
            conversation_id: conv1.clone(),
            skeleton_kind: AssetSkeletonKind::Video,
            mode: Some(MediaGenMode::Video),
            size: "480x832".into(),
            seconds: Some(3),
            model_id: "studio-video-v2".into(),
            model_label: "Video Studio".into(),
        });

        // Completion / failure / stop clears progress + active skeleton unconditionally.
        state.mark_turn_stopped();
        assert!(!state.thinking);
        assert_eq!(state.media_gen_progress, None);
        assert_eq!(state.active_media_gen, None);

        // Conversation switch also clears any transient progress & playback state.
        state.media_gen_progress = Some("Generating image...".into());
        state.playing_video_msg_id = Some("m-1".into());
        assert!(select_conversation(&mut state, &conv2));
        assert_eq!(state.media_gen_progress, None);
        assert_eq!(state.active_media_gen, None);
        assert_eq!(state.playing_video_msg_id, None);
    }

    #[test]
    fn derives_asset_type_skeletons_aspect_dimensions_and_progress_percent() {
        use crate::state::asset_skeleton_kind_for;

        assert_eq!(
            asset_skeleton_kind_for(Some(MediaGenMode::Video), false),
            Some(AssetSkeletonKind::Video)
        );
        assert_eq!(
            asset_skeleton_kind_for(Some(MediaGenMode::Motion), false),
            Some(AssetSkeletonKind::Video)
        );
        assert_eq!(
            asset_skeleton_kind_for(Some(MediaGenMode::Swap), false),
            Some(AssetSkeletonKind::Video)
        );
        assert_eq!(
            asset_skeleton_kind_for(Some(MediaGenMode::Image), false),
            Some(AssetSkeletonKind::Image)
        );
        assert_eq!(
            asset_skeleton_kind_for(None, true),
            Some(AssetSkeletonKind::Audio)
        );
        assert_eq!(asset_skeleton_kind_for(None, false), None);

        // Aspect-matched video skeleton sizes
        assert_eq!(
            skeleton_dimensions_px(AssetSkeletonKind::Video, "480x832"),
            (228.0, 405.0)
        );
        assert_eq!(
            skeleton_dimensions_px(AssetSkeletonKind::Video, "1280x720"),
            (360.0, 202.0)
        );
        assert_eq!(
            skeleton_dimensions_px(AssetSkeletonKind::Video, "1024x1024"),
            (260.0, 260.0)
        );
        assert_eq!(
            skeleton_dimensions_px(AssetSkeletonKind::Image, "1024x1024"),
            (268.0, 268.0)
        );
        assert_eq!(
            skeleton_dimensions_px(AssetSkeletonKind::Audio, "audio"),
            (360.0, 96.0)
        );

        assert_eq!(
            parse_progress_percent(Some("Generating video... 40%")),
            Some(40)
        );
        assert_eq!(
            parse_progress_percent(Some("Generating motion video (96%)...")),
            Some(96)
        );
        assert_eq!(
            parse_progress_percent(Some("Generating video... queued")),
            None
        );
        assert_eq!(parse_progress_percent(None), None);

        let video_gen = ActiveMediaGeneration {
            conversation_id: "conv-1".into(),
            skeleton_kind: AssetSkeletonKind::Video,
            mode: Some(MediaGenMode::Video),
            size: "480x832".into(),
            seconds: Some(3),
            model_id: "studio-video-v2".into(),
            model_label: "studio-video-v2".into(),
        };
        assert_eq!(skeleton_status_label(&video_gen), "Generating 9:16 · 3s");

        let motion_gen = ActiveMediaGeneration {
            mode: Some(MediaGenMode::Motion),
            ..video_gen.clone()
        };
        assert_eq!(skeleton_status_label(&motion_gen), "Motion transfer");

        let swap_gen = ActiveMediaGeneration {
            mode: Some(MediaGenMode::Swap),
            ..video_gen
        };
        assert_eq!(skeleton_status_label(&swap_gen), "Character swap");
    }

    #[test]
    fn conversation_column_and_portrait_video_skeleton_have_non_cramped_widths() {
        const {
            assert!(CHAT_COLUMN_MAX_WIDTH >= 900.0);
            assert!(CHAT_COLUMN_MAX_WIDTH == 960.0);
            assert!(HOME_COLUMN_MAX_WIDTH == 760.0);
            assert!(CHAT_USER_BUBBLE_MAX_WIDTH >= 640.0);
            assert!(CHAT_USER_BUBBLE_MAX_WIDTH < CHAT_COLUMN_MAX_WIDTH);
        }

        let (portrait_w, portrait_h) = skeleton_dimensions_px(AssetSkeletonKind::Video, "480x832");
        assert!(portrait_w >= 220.0);
        assert!(portrait_h > portrait_w);
        assert_eq!((portrait_w, portrait_h), (228.0, 405.0));

        let label = skeleton_status_label(&ActiveMediaGeneration {
            conversation_id: "conv-1".into(),
            skeleton_kind: AssetSkeletonKind::Video,
            mode: Some(MediaGenMode::Video),
            size: "480x832".into(),
            seconds: Some(3),
            model_id: "studio-video-v2".into(),
            model_label: "Video Studio".into(),
        });
        assert!(
            label.chars().count() <= 22,
            "portrait 9:16 skeleton status label should stay concise to avoid clipping: {label}"
        );
    }

    #[test]
    fn inline_media_card_hides_raw_filesystem_paths_and_resolves_video_poster_and_frames() {
        let tmp = std::env::temp_dir().join(format!(
            "eigna-inline-media-card-test-{}",
            current_epoch_ms()
        ));
        std::fs::create_dir_all(&tmp).unwrap();
        let mp4_path = tmp.join("video-reel_1.mp4");
        let poster_path = video_poster_path_for_mp4(&mp4_path);
        let frames_dir = video_frames_dir_for_mp4(&mp4_path);
        std::fs::create_dir_all(&frames_dir).unwrap();
        std::fs::write(&mp4_path, b"\x00\x00\x00\x18ftypmp42\x00\x00\x00\x00").unwrap();
        std::fs::write(&poster_path, b"jpg-poster").unwrap();
        std::fs::write(frames_dir.join("f01.jpg"), b"f1").unwrap();
        std::fs::write(frames_dir.join("f02.jpg"), b"f2").unwrap();

        let asset = GeneratedMediaAsset {
            kind: GeneratedMediaKind::Video,
            path: mp4_path.to_string_lossy().to_string(),
            size: "480x832".into(),
            seconds: Some(3),
            prompt: "Sunset".into(),
            model_id: "studio-video-v2".into(),
            poster_path: None,
            preview_frames: Vec::new(),
        };

        let badge = generated_media_badge_label(&asset);
        assert_eq!(badge, "VIDEO · 9:16 · 3s");
        assert!(!badge.contains("/Users/"));
        assert!(!badge.contains(".config/eigna"));
        assert_eq!(inline_video_card_dimensions_px("480x832"), (248.0, 440.0));
        assert_eq!(inline_video_card_dimensions_px("1280x720"), (380.0, 214.0));
        assert_eq!(inline_video_card_dimensions_px("1024x1024"), (280.0, 280.0));

        let (resolved_poster, resolved_frames) = resolved_media_preview_paths(&asset);
        assert_eq!(
            resolved_poster,
            Some(poster_path.to_string_lossy().to_string())
        );
        assert_eq!(resolved_frames.len(), 2);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn brand_new_forged_bot_binds_org_media_model_and_accepts_ref_image_on_first_turn() {
        use crate::views::forge::forge_coworker_with_binding;

        let mut state = AppState::bootstrap();
        state.models.push(ModelItem {
            id: "studio-video-v2".into(),
            name: "Studio Video".into(),
            version: "v2".into(),
            status: "ready".into(),
            auto_learning_units: 0,
            auto_learning_target: 100,
            tier: crate::api::EignaModelTier::Company,
            kind: "media".into(),
            variant: None,
            business: Some("media".into()),
            pack_kind: Some("media".into()),
            readiness: Some("ready".into()),
            missing: Vec::new(),
            serving_state: None,
            protocol_uri: None,
            hardware: None,
            base_models: Vec::new(),
            capabilities: Some(ModelCapabilities {
                text_in: true,
                text_out: true,
                image_in: true,
                video_in_native: false,
                video_via_tools: false,
                audio_file_in: false,
                audio_duplex_live: false,
                image_gen: true,
                video_gen: true,
                video_edit: true,
                tools: false,
            }),
        });
        // Even with selected_model_id unset (fresh AutoRouter bot), active org media model binds immediately.
        state.selected_model_id = None;
        let forged = forge_coworker_with_binding(&mut state, "Reel Maker", "Video", "");
        let conv_id = state.create_conversation(&forged.id, None);
        assert_eq!(
            state.resolved_model_id_for_conversation(&conv_id),
            "studio-video-v2"
        );

        let caps = state.active_capabilities_for_conversation(&conv_id);
        assert!(caps.video_gen);
        assert!(caps.video_edit);
        assert!(caps.image_gen);
        assert!(caps.image_in);
        assert_eq!(state.effective_media_mode(&caps), Some(MediaGenMode::Video));

        // Attaching a reference image succeeds immediately on turn 1 with zero reload/bot switch.
        let route = state
            .stage_attachment_with_capabilities(
                "frame.png".into(),
                "image".into(),
                Some("/tmp/frame.png".into()),
                Some("iVBORw0KGgo=".into()),
                &caps,
            )
            .expect("brand-new bot should accept reference image immediately");
        assert_eq!(route, AttachmentRoute::Direct);
        assert!(state
            .attached_file_meta
            .as_ref()
            .is_some_and(|m| m.is_image && m.reference_image_b64.is_some()));
    }

    #[test]
    fn composer_plus_menu_and_model_capabilities_summary_gate_strictly_by_capabilities() {
        // 1. Text-only model: NO media or duplex items in Model Capabilities section.
        let text_caps = ModelCapabilities::text_only();
        let (text_primary, text_model_caps) = composer_plus_menu_items(&text_caps, false);
        assert_eq!(
            text_primary.iter().map(|i| i.action).collect::<Vec<_>>(),
            vec![
                ComposerPlusAction::AddPhotosAndFiles,
                ComposerPlusAction::ImportSessions,
                ComposerPlusAction::NewGroup,
            ]
        );
        assert!(text_model_caps.is_empty());
        assert_eq!(text_caps.summary_labels(), vec!["Text"]);
        assert_eq!(
            text_caps.capabilities_caption(),
            "Model Capabilities · Text"
        );

        // 2. studio-video-v2 (Video + Motion + Swap + Image): exposes all 4 media capabilities + ref/driving media attach.
        let video_caps = ModelCapabilities {
            text_in: true,
            text_out: true,
            image_in: true,
            video_in_native: false,
            video_via_tools: false,
            audio_file_in: false,
            audio_duplex_live: false,
            image_gen: true,
            video_gen: true,
            video_edit: true,
            tools: false,
        };
        let (vid_primary, vid_model_caps) = composer_plus_menu_items(&video_caps, true);
        assert_eq!(
            vid_primary.iter().map(|i| i.action).collect::<Vec<_>>(),
            vec![
                ComposerPlusAction::AddPhotosAndFiles,
                ComposerPlusAction::AddReferenceImage,
                ComposerPlusAction::AddDrivingVideo,
                ComposerPlusAction::ImportSessions,
                ComposerPlusAction::NewGroup,
                ComposerPlusAction::SpawnBot,
            ]
        );
        assert_eq!(
            vid_model_caps.iter().map(|i| i.action).collect::<Vec<_>>(),
            vec![
                ComposerPlusAction::CreateVideo,
                ComposerPlusAction::MotionTransfer,
                ComposerPlusAction::CharacterSwap,
                ComposerPlusAction::CreateImage,
            ]
        );
        assert_eq!(
            video_caps.capabilities_caption(),
            "Model Capabilities · Video · Motion · Swap · Image"
        );

        // 3. eigna-voice-duplex (Duplex Voice + Vision): exposes Talk live using official Eigna mark SVG.
        let duplex_caps = ModelCapabilities {
            text_in: true,
            text_out: true,
            image_in: true,
            video_in_native: false,
            video_via_tools: false,
            audio_file_in: true,
            audio_duplex_live: true,
            image_gen: false,
            video_gen: false,
            video_edit: false,
            tools: false,
        };
        let (_, duplex_model_caps) = composer_plus_menu_items(&duplex_caps, false);
        assert_eq!(duplex_model_caps.len(), 1);
        assert_eq!(duplex_model_caps[0].action, ComposerPlusAction::TalkLive);
        assert_eq!(duplex_model_caps[0].icon_path, EIGNA_MARK_ICON_PATH);
        assert_eq!(
            duplex_caps.capabilities_caption(),
            "Model Capabilities · Duplex Voice · Vision"
        );

        // 4. Copy compliance across all generated captions & menu items (no forbidden terms or '--').
        for caps in [&text_caps, &video_caps, &duplex_caps] {
            let caption = caps.capabilities_caption();
            let lower = caption.to_ascii_lowercase();
            assert!(!lower.contains("beta"));
            assert!(!lower.contains("connector"));
            assert!(!lower.contains("integration"));
            assert!(!lower.contains("coworker"));
            assert!(!caption.contains("--"));
            assert!(!caption.contains('\u{2014}'));
            let (primary, cap_items) = composer_plus_menu_items(caps, true);
            for item in primary.into_iter().chain(cap_items) {
                for text in [item.title, item.subtitle] {
                    let lc = text.to_ascii_lowercase();
                    assert!(!lc.contains("beta"));
                    assert!(!lc.contains("connector"));
                    assert!(!lc.contains("integration"));
                    assert!(!lc.contains("coworker"));
                    assert!(!text.contains("--"));
                    assert!(!text.contains('\u{2014}'));
                }
            }
        }
    }

    #[test]
    fn composer_plus_menu_toggle_dismissal_and_video_preset_cycling() {
        let mut state = AppState::bootstrap();
        assert!(!state.composer_plus_menu_open);

        // Opening + menu closes competing engine picker.
        state.engine_picker_open = true;
        state.toggle_composer_plus_menu();
        assert!(state.composer_plus_menu_open);
        assert!(!state.engine_picker_open);

        // Escape / close_all_popovers dismisses + menu.
        assert!(state.close_all_popovers());
        assert!(!state.composer_plus_menu_open);

        // Conversation switch closes + menu cleanly.
        state.toggle_composer_plus_menu();
        let conv2 = state.create_conversation("cw-general", Some("Other".into()));
        assert!(select_conversation(&mut state, &conv2));
        assert!(!state.composer_plus_menu_open);

        // VideoAspectPreset cycles cleanly through all 4 stops and wraps.
        assert_eq!(
            VideoAspectPreset::Portrait9x16.next(),
            VideoAspectPreset::Landscape16x9
        );
        assert_eq!(
            VideoAspectPreset::Landscape16x9.next(),
            VideoAspectPreset::Hd720p16x9
        );
        assert_eq!(
            VideoAspectPreset::Hd720p16x9.next(),
            VideoAspectPreset::Hd720p9x16
        );
        assert_eq!(
            VideoAspectPreset::Hd720p9x16.next(),
            VideoAspectPreset::Portrait9x16
        );

        // Dictation and live duplex remain mutually exclusive.
        let duplex_caps = ModelCapabilities {
            audio_duplex_live: true,
            ..ModelCapabilities::text_only()
        };
        state.voice_dictation_active = true;
        assert_eq!(state.toggle_live_duplex(&duplex_caps), Ok(true));
        assert!(state.live_duplex_active);
        assert!(!state.voice_dictation_active);
    }

    #[test]
    fn user_bubble_text_child_omits_w_full_min_w_0_so_taffy_never_collapses_to_single_char_column()
    {
        // Regression guard for Taffy 0.9 / GPUI: placing `.w_full().min_w_0()` on a text child
        // inside an auto-sized `flex_col()` user bubble causes Taffy's MinContent cross-size probe
        // to measure text at `0px` and cache a 1-character-wide vertical strip.
        let src = include_str!("chat.rs");
        let bubble_start = src
            .find(".max_w(px(CHAT_USER_BUBBLE_MAX_WIDTH))")
            .expect("user bubble max_w anchor must exist in chat.rs");
        let bubble_slice = &src[bubble_start..];
        let text_branch_start = bubble_slice
            .find(".when(!safe_text.trim().is_empty()")
            .expect("user bubble text branch must exist");
        let text_branch_end = bubble_slice[text_branch_start..]
            .find("}),")
            .expect("user bubble text branch terminator must exist");
        let text_branch = &bubble_slice[text_branch_start..text_branch_start + text_branch_end];

        assert!(
            text_branch.contains(".text_sm()") && text_branch.contains(".line_height(px(21.0))"),
            "user bubble text child must keep typography styling: {text_branch}"
        );
        assert!(
            !text_branch.contains(".w_full()"),
            "user bubble text child inside auto-sized flex_col must NOT set .w_full(): {text_branch}"
        );
        assert!(
            !text_branch.contains(".min_w_0()"),
            "user bubble text child inside auto-sized flex_col must NOT set .min_w_0(): {text_branch}"
        );
        assert!(
            bubble_slice[..text_branch_start].contains("user_image_thumbs"),
            "user bubble must keep thumbnail container alongside horizontal text"
        );
    }

    #[test]
    fn bot_and_group_hero_rows_enforce_full_width_non_shrinking_layout_and_zero_12_min_wall() {
        let src = include_str!("chat.rs");
        let prod_src = src.split("#[cfg(test)]").next().unwrap_or(src);
        assert!(
            !prod_src.contains("~12 min"),
            "chat.rs must never show the legacy dead-end warming wall"
        );
        // Verify both hero rows set explicit .w_full().min_w_0().flex_shrink_0() before .flex().items_center().gap_4()
        let hero_anchor = "Minimal Bot or Group intro";
        let hero_start = prod_src
            .find(hero_anchor)
            .expect("hero section anchor must exist");
        let hero_end = prod_src[hero_start..]
            .find("Thread messages")
            .expect("thread messages anchor must exist");
        let hero_section = prod_src[hero_start..hero_start + hero_end].replace("\r\n", "\n");
        let compact_hero: String = hero_section
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        let guarded_rows = compact_hero
            .matches(".w_full().min_w_0().flex_shrink_0().flex().items_center().gap_4()")
            .count();
        assert_eq!(
            guarded_rows, 2,
            "both Group hero row and Bot hero row must carry w_full + min_w_0 + flex_shrink_0"
        );
    }

    #[test]
    fn chat_and_home_wire_external_paths_drop_and_explicit_64px_composer_preview() {
        let chat_src = include_str!("chat.rs");
        let home_src = include_str!("home.rs");

        for (name, src) in [("chat.rs", chat_src), ("home.rs", home_src)] {
            assert!(
                src.contains("drag_over::<gpui::ExternalPaths>"),
                "{name} must style ExternalPaths drag-over state"
            );
            assert!(
                src.contains("handle_external_paths_drop"),
                "{name} must wire ExternalPaths on_drop handler"
            );
        }

        let preview_start = chat_src
            .find("pub fn render_composer_attachment_preview(")
            .expect("render_composer_attachment_preview must exist");
        let preview_end = (preview_start + 7000).min(chat_src.len());
        let preview_slice = &chat_src[preview_start..preview_end];
        assert!(
            preview_slice.contains("img(preview_path.unwrap_or_default())")
                && preview_slice.contains(".size(px(64.0))"),
            "composer attachment thumbnail must paint gpui::img with explicit concrete 64px bounds"
        );
    }

    #[test]
    fn reply_to_user_and_bot_messages_preserves_clean_content_and_clears_on_switch() {
        let mut state = AppState::bootstrap();
        let conv_id = state.selected_conversation_id.clone();

        // 1. User message followed by Bot message.
        let user_msg = append_user_message(&mut state, "Draft launch checklist").expect("user msg");
        let bot_msg = ChatMessage {
            id: "m-2".into(),
            role: "assistant".into(),
            content: "Here is the 3-step launch checklist.".into(),
            timestamp: "Now".into(),
            engine_label: Some("Eigna".into()),
            routing_receipt: None,
            reasoning_content: None,
            handoffs: Vec::new(),
            sender_bot_id: Some("cw-general".into()),
            generated_media: None,
            attached_image_paths: Vec::new(),
            reply_to: None,
        };
        state.push_message(&conv_id, bot_msg.clone());

        // 2. Replying to a Bot message sets pending_reply and embeds quote on sent user message.
        let bot_quote = build_reply_quote(&bot_msg, "Eigna");
        state.set_pending_reply(bot_quote.clone());
        assert_eq!(state.pending_reply.as_ref(), Some(&bot_quote));

        let taken = state.pending_reply.take();
        let sent =
            append_user_message_with_reply(&mut state, "Expand step 2", Vec::new(), taken.clone())
                .expect("reply sent");
        assert_eq!(sent.content, "Expand step 2");
        assert_eq!(sent.reply_to.as_ref(), Some(&bot_quote));
        assert_eq!(
            crate::api::format_prompt_with_reply(&sent.content, sent.reply_to.as_ref()),
            "Replying to Eigna: \"Here is the 3-step launch checklist.\"\n\nExpand step 2"
        );

        // 3. Replying to own User message labels sender as "You" and clears on conversation switch.
        let self_quote = build_reply_quote(&user_msg, "Eigna");
        assert_eq!(self_quote.sender_label, "You");
        state.set_pending_reply(self_quote);
        assert!(state.pending_reply.is_some());

        let other_conv = state.create_conversation("cw-general", Some("Second".into()));
        assert!(state.pending_reply.is_none());

        state.set_pending_reply(bot_quote);
        assert!(select_conversation(&mut state, &conv_id));
        assert!(state.pending_reply.is_none());
        assert!(select_conversation(&mut state, &other_conv));

        // 4. Both User and Bot messages wire vector icon Reply + Copy + Helpful + Save controls in chat.rs.
        let chat_src = include_str!("chat.rs");
        assert!(chat_src.matches("\"msg-reply-{}\"").count() >= 2);
        assert!(chat_src.matches("\"msg-copy-{}\"").count() >= 2);
        assert!(chat_src.contains("MessageActionIcon::Reply"));
        assert!(chat_src.contains("MessageActionIcon::Copy"));
        assert!(chat_src.contains("MessageActionIcon::Check"));
        assert!(chat_src.contains("MessageActionIcon::Helpful"));
        assert!(chat_src.contains("MessageActionIcon::Save"));
        assert!(!chat_src.contains(".child(\"Reply\")"));
        assert!(!chat_src.contains(".child(\"Save\")"));
    }

    #[test]
    fn handoff_transport_badge_formats_acp_pq_cloud_stdio_and_latency_cleanly() {
        let base_event = |transport: Option<&str>,
                          status: HandoffStatus,
                          elapsed_ms: Option<u64>| BotHandoffEvent {
            id: "h-1".into(),
            from_bot_id: "cw-general".into(),
            from_bot_name: "Eigna".into(),
            to_bot_id: Some("cw-coding".into()),
            to_name: "Coding Bot".into(),
            kind: HandoffKind::BotToBot,
            status,
            summary: "Audit TLS".into(),
            target_conversation_id: None,
            target_group_id: None,
            transport_label: transport.map(str::to_string),
            elapsed_ms,
        };

        assert_eq!(
            format_handoff_transport_badge(&base_event(
                Some("ACP · eigna://bot/cw-coding"),
                HandoffStatus::Running,
                None,
            ))
            .as_deref(),
            Some("ACP · eigna://")
        );
        assert_eq!(
            format_handoff_transport_badge(&base_event(
                Some("ACP · eigna://bot/cw-coding"),
                HandoffStatus::Completed,
                Some(318),
            ))
            .as_deref(),
            Some("ACP · eigna:// · 318 ms")
        );
        assert_eq!(
            format_handoff_transport_badge(&base_event(
                Some("ACP · Cloud microVM · eigna://bot/cw-coding"),
                HandoffStatus::Completed,
                Some(1420),
            ))
            .as_deref(),
            Some("ACP · Cloud microVM · eigna:// · 1.4s")
        );
        assert_eq!(
            format_handoff_transport_badge(&base_event(
                Some("ACP · stdio"),
                HandoffStatus::Completed,
                Some(520),
            ))
            .as_deref(),
            Some("ACP · stdio · 520 ms")
        );
        assert_eq!(
            format_handoff_transport_badge(&base_event(
                Some("ACP · Guard"),
                HandoffStatus::Refused,
                None,
            ))
            .as_deref(),
            Some("ACP · Guard")
        );
        assert!(
            format_handoff_transport_badge(&base_event(None, HandoffStatus::Completed, None,))
                .is_none()
        );
    }

    #[test]
    fn chat_auto_scroll_arms_on_initial_load_and_clears_so_upward_scroll_is_not_fought() {
        let mut tracker = ChatAutoScrollState::default();
        assert!(tracker.pending_scroll_to_bottom);

        // First render into an existing conversation scrolls to bottom and consumes the flag.
        assert!(tracker.should_scroll_to_bottom_on_render(Some("conv-1"), 12, 42, false));
        assert!(!tracker.pending_scroll_to_bottom);

        // Subsequent static render (user scrolled up reading history) must NOT snap back down.
        assert!(!tracker.should_scroll_to_bottom_on_render(Some("conv-1"), 12, 42, false));
    }

    #[test]
    fn chat_auto_scroll_triggers_on_conversation_switch_and_route_return() {
        let mut tracker = ChatAutoScrollState::default();
        assert!(tracker.should_scroll_to_bottom_on_render(Some("conv-1"), 5, 20, false));
        assert!(!tracker.should_scroll_to_bottom_on_render(Some("conv-1"), 5, 20, false));

        // Switching to another conversation scrolls to bottom even if user was scrolled up.
        assert!(tracker.should_scroll_to_bottom_on_render(Some("conv-2"), 30, 80, false));
        assert!(!tracker.should_scroll_to_bottom_on_render(Some("conv-2"), 30, 80, false));

        // Leaving Route::Chat (e.g. to Models/Settings/Forge/Home) and returning scrolls to bottom.
        tracker.note_left_chat_route();
        assert!(tracker.should_scroll_to_bottom_on_render(Some("conv-2"), 30, 80, false));
        assert!(!tracker.should_scroll_to_bottom_on_render(Some("conv-2"), 30, 80, false));
    }

    #[test]
    fn chat_auto_scroll_follows_streaming_only_when_near_bottom_or_explicitly_armed() {
        let mut tracker = ChatAutoScrollState::default();
        assert!(tracker.should_scroll_to_bottom_on_render(Some("conv-1"), 2, 10, true));

        // Streaming token arrives while user is near bottom -> auto-scrolls.
        assert!(tracker.should_scroll_to_bottom_on_render(Some("conv-1"), 2, 35, true));
        // New message arrives while user is near bottom -> auto-scrolls.
        assert!(tracker.should_scroll_to_bottom_on_render(Some("conv-1"), 3, 12, true));

        // User scrolled up reading history -> streaming & new messages do NOT fight scroll.
        assert!(!tracker.should_scroll_to_bottom_on_render(Some("conv-1"), 3, 60, false));
        assert!(!tracker.should_scroll_to_bottom_on_render(Some("conv-1"), 4, 15, false));

        // Sending a user message explicitly arms scroll -> jumps to bottom even if scrolled up.
        tracker.arm();
        assert!(tracker.pending_scroll_to_bottom);
        assert!(tracker.should_scroll_to_bottom_on_render(Some("conv-1"), 5, 22, false));
        assert!(!tracker.pending_scroll_to_bottom);
        assert!(!tracker.should_scroll_to_bottom_on_render(Some("conv-1"), 5, 22, false));
    }

    #[test]
    fn chat_near_bottom_offset_math_matches_gpui_negative_scroll_coordinates() {
        // Content fits in viewport (no overflow) -> always near bottom.
        assert!(is_chat_offset_near_bottom(0.0, 0.0));
        // Exactly at bottom (-1000 of max 1000).
        assert!(is_chat_offset_near_bottom(-1000.0, 1000.0));
        // Within 120px threshold of bottom.
        assert!(is_chat_offset_near_bottom(-900.0, 1000.0));
        assert!(is_chat_offset_near_bottom(-880.0, 1000.0));
        // Scrolled up past threshold -> NOT near bottom.
        assert!(!is_chat_offset_near_bottom(-850.0, 1000.0));
        assert!(!is_chat_offset_near_bottom(0.0, 1000.0));
    }

    #[test]
    fn validate_openable_attachment_target_accepts_web_urls_and_existing_files() {
        assert_eq!(
            validate_openable_attachment_target("https://docs.eigna.ai/getting-started"),
            Ok(OpenTarget::WebUrl(
                "https://docs.eigna.ai/getting-started".to_string()
            ))
        );
        assert_eq!(
            validate_openable_attachment_target("  http://example.com/path?a=1#top  "),
            Ok(OpenTarget::WebUrl(
                "http://example.com/path?a=1#top".to_string()
            ))
        );

        // Reject unsafe schemes and malformed URLs.
        assert!(validate_openable_attachment_target("javascript:alert(1)").is_err());
        assert!(validate_openable_attachment_target("JAVASCRIPT:void(0)").is_err());
        assert!(
            validate_openable_attachment_target("data:text/html,<script>alert(1)</script>")
                .is_err()
        );
        assert!(validate_openable_attachment_target("vbscript:msgbox(1)").is_err());
        assert!(validate_openable_attachment_target("https://example.com/with space").is_err());
        assert!(validate_openable_attachment_target("https://example.com/\nfoo").is_err());
        assert!(validate_openable_attachment_target("https:///missing-host").is_err());
        assert!(validate_openable_attachment_target("").is_err());

        // Existing local file is accepted as LocalFile; missing path is rejected.
        let tmp_file = std::env::temp_dir().join(format!(
            "eigna-clickable-attachment-test-{}.txt",
            std::process::id()
        ));
        std::fs::write(&tmp_file, b"ok").expect("write temp file");
        let tmp_str = tmp_file.to_string_lossy().to_string();
        assert_eq!(
            validate_openable_attachment_target(&tmp_str),
            Ok(OpenTarget::LocalFile(tmp_str.clone()))
        );
        let _ = std::fs::remove_file(&tmp_file);
        assert!(validate_openable_attachment_target(&tmp_str).is_err());
    }
}
