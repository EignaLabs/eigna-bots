//! Progressive metallic plan tier badges and the animated `∞ Unlimited` medallion.
//!
//! Renders brushed metal surfaces, 3D cut-bevel specular rims, pointer-reactive sheen,
//! and a vector `PathBuilder` lemniscate `∞` emblem for `CloudPlanTier::Unlimited`.
//! Idle badges consume 0% CPU; lightweight sheen drift runs only while a badge is hovered.

use crate::theme::{EignaBotsTheme, ThemeMode};
use crate::views::shell::EignaBotsShell;
use eigna_sandboxd::CloudPlanTier;
use gpui::{
    canvas, div, fill, linear_color_stop, linear_gradient, point, prelude::*, px, rgb, rgba, size,
    AnyElement, Bounds, BoxShadow, ContentMask, Context, Corners, Edges, FontWeight, Hsla,
    PaintQuad, PathBuilder, Pixels, Rgba, SharedString, Window,
};
use std::cell::RefCell;
use std::f32::consts::TAU;
use std::rc::Rc;

/// Visual material rung along the progressive price-to-richness metallic ladder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MetallicMaterial {
    /// Matte unlit slate hairline (`FreeLocal`).
    MatteSlate = 0,
    /// Brushed dark graphite metal bands (`Starter`).
    BrushedGraphite = 1,
    /// Polished brushed silver/titanium (`Pro` / `ProCloud`).
    BrushedSilverTitanium = 2,
    /// Anodized cobalt-blue brushed metal (`Team`).
    AnodizedCobalt = 3,
    /// Anodized royal-violet brushed metal (`Enterprise`).
    AnodizedRoyalViolet = 4,
    /// Signature brushed obsidian-platinum with animated iridescence and `∞` emblem (`Unlimited`).
    IridescentObsidianPlatinum = 5,
}

/// Complete material specification for a plan badge tier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MetallicBadgeSpec {
    pub material: MetallicMaterial,
    pub rank: u8,
    pub label: &'static str,
    pub has_infinity_emblem: bool,
    pub has_sheen: bool,
    pub has_iridescence: bool,
    pub glow_alpha: f32,
    /// Primary horizontal brushed metal band colors `[top_band, mid_band, low_band, specular_edge]`.
    pub metal_bands: [u32; 4],
    pub border_hex: u32,
    pub ink_hex: u32,
    pub glow_hex: u32,
}

/// Pointer & animation state driving a badge's specular sheen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanBadgeHoverState {
    pub hovered: bool,
    /// Normalized cursor X in `[0.0, 1.0]` across the badge width.
    pub hover_x: f32,
    /// Normalized cursor Y in `[0.0, 1.0]` across the badge height.
    pub hover_y: f32,
    /// Smooth drift phase in `[0.0, 1.0)` updated only while hovered.
    pub phase: f32,
}

impl Default for PlanBadgeHoverState {
    fn default() -> Self {
        Self {
            hovered: false,
            hover_x: 0.5,
            hover_y: 0.5,
            phase: 0.0,
        }
    }
}

/// Size preset so the same metallic component adapts cleanly to sidebar, bot panel, and settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanBadgeSize {
    Compact,
    Regular,
}

/// Eigna iridescence anchor stops: Silver (`#E6EEF9`) -> Eigna Purple (`#9B7BFF`) -> Eigna Electric Blue (`#5EA8FF`).
pub const IRIDESCENT_SILVER: (u8, u8, u8) = (0xE6, 0xEE, 0xF9);
pub const IRIDESCENT_PURPLE: (u8, u8, u8) = (0x9B, 0x7B, 0xFF);
pub const IRIDESCENT_BLUE: (u8, u8, u8) = (0x5E, 0xA8, 0xFF);

/// Smoothly interpolates an iridescent RGB color across Silver -> Eigna Purple -> Eigna Electric Blue
/// -> Silver for any `t` (wrapped cleanly into `[0.0, 1.0)`).
pub fn sample_iridescent_rgb(t: f32) -> (u8, u8, u8) {
    let wrapped = if t.is_finite() {
        t.rem_euclid(1.0)
    } else {
        0.0
    };
    let (a, b, local) = if wrapped < 1.0 / 3.0 {
        (IRIDESCENT_SILVER, IRIDESCENT_PURPLE, wrapped * 3.0)
    } else if wrapped < 2.0 / 3.0 {
        (
            IRIDESCENT_PURPLE,
            IRIDESCENT_BLUE,
            (wrapped - 1.0 / 3.0) * 3.0,
        )
    } else {
        (
            IRIDESCENT_BLUE,
            IRIDESCENT_SILVER,
            (wrapped - 2.0 / 3.0) * 3.0,
        )
    };
    // Smoothstep easing for liquid metallic transitions between stops.
    let s = local * local * (3.0 - 2.0 * local);
    let lerp = |c0: u8, c1: u8| -> u8 {
        ((f32::from(c0) + (f32::from(c1) - f32::from(c0)) * s).round()).clamp(0.0, 255.0) as u8
    };
    (lerp(a.0, b.0), lerp(a.1, b.1), lerp(a.2, b.2))
}

/// Converts `(r, g, b)` and alpha in `[0.0, 1.0]` into GPUI `Rgba`.
fn rgb_alpha((r, g, b): (u8, u8, u8), alpha: f32) -> Rgba {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
    let hex = (u32::from(r) << 24) | (u32::from(g) << 16) | (u32::from(b) << 8) | a;
    rgba(hex)
}

/// Converts 24-bit RGB hex and alpha into GPUI `Rgba`.
fn hex_alpha(hex: u32, alpha: f32) -> Rgba {
    let r = ((hex >> 16) & 0xFF) as u8;
    let g = ((hex >> 8) & 0xFF) as u8;
    let b = (hex & 0xFF) as u8;
    rgb_alpha((r, g, b), alpha)
}

/// Maps any [`MetallicMaterial`] rung to its full visual specification for the active theme.
pub fn spec_for_material(
    material: MetallicMaterial,
    label: &'static str,
    mode: ThemeMode,
) -> MetallicBadgeSpec {
    match material {
        MetallicMaterial::MatteSlate => match mode {
            ThemeMode::Dark => MetallicBadgeSpec {
                material,
                rank: 0,
                label,
                has_infinity_emblem: false,
                has_sheen: false,
                has_iridescence: false,
                glow_alpha: 0.0,
                metal_bands: [0x22262E, 0x1B1E25, 0x171A20, 0x2F3540],
                border_hex: 0x323844,
                ink_hex: 0x9BA3B0,
                glow_hex: 0x000000,
            },
            ThemeMode::Light => MetallicBadgeSpec {
                material,
                rank: 0,
                label,
                has_infinity_emblem: false,
                has_sheen: false,
                has_iridescence: false,
                glow_alpha: 0.0,
                metal_bands: [0xF3F5F8, 0xECEFF4, 0xE6EAF0, 0xFFFFFF],
                border_hex: 0xD3D9E2,
                ink_hex: 0x5B6472,
                glow_hex: 0x000000,
            },
        },
        MetallicMaterial::BrushedGraphite => MetallicBadgeSpec {
            material,
            rank: 1,
            label,
            has_infinity_emblem: false,
            has_sheen: true,
            has_iridescence: false,
            glow_alpha: 0.0,
            metal_bands: [0x8E98A8, 0x47505E, 0x22272F, 0xB8C2D2],
            border_hex: 0x6F7A8C,
            ink_hex: 0xF3F6FB,
            glow_hex: 0x8E98A8,
        },
        MetallicMaterial::BrushedSilverTitanium => MetallicBadgeSpec {
            material,
            rank: 2,
            label,
            has_infinity_emblem: false,
            has_sheen: true,
            has_iridescence: false,
            glow_alpha: 0.08,
            metal_bands: [0xFFFFFF, 0xD6DEEC, 0x8A96AB, 0xEFF4FF],
            border_hex: match mode {
                ThemeMode::Dark => 0xD6DEEC,
                ThemeMode::Light => 0x8F9BB0,
            },
            ink_hex: 0x141922,
            glow_hex: 0xD6DEEC,
        },
        MetallicMaterial::AnodizedCobalt => MetallicBadgeSpec {
            material,
            rank: 3,
            label,
            has_infinity_emblem: false,
            has_sheen: true,
            has_iridescence: false,
            glow_alpha: 0.20,
            metal_bands: [0xCFE6FF, 0x5EA8FF, 0x1D4C9A, 0x88C2FF],
            border_hex: 0x88C2FF,
            ink_hex: 0xF7FBFF,
            glow_hex: 0x5EA8FF,
        },
        MetallicMaterial::AnodizedRoyalViolet => MetallicBadgeSpec {
            material,
            rank: 4,
            label,
            has_infinity_emblem: false,
            has_sheen: true,
            has_iridescence: false,
            glow_alpha: 0.28,
            metal_bands: [0xEBDFFF, 0x9B7BFF, 0x3D238B, 0xBCA3FF],
            border_hex: 0xBCA3FF,
            ink_hex: 0xFBF9FF,
            glow_hex: 0x9B7BFF,
        },
        MetallicMaterial::IridescentObsidianPlatinum => MetallicBadgeSpec {
            material,
            rank: 5,
            label,
            has_infinity_emblem: true,
            has_sheen: true,
            has_iridescence: true,
            glow_alpha: 0.34,
            metal_bands: [0x3C465E, 0x1A1F2C, 0x10141E, 0xE6EEF9],
            border_hex: 0x8FA3C7,
            ink_hex: 0xF4F7FC,
            glow_hex: 0x9B7BFF,
        },
    }
}

/// Metallic holographic purple badge specification for NCM architecture models (`✦ NCM`),
/// echoing the iridescent metallic craft of the `Unlimited` plan badge in deep royal violet.
pub fn metallic_spec_for_ncm(_mode: ThemeMode) -> MetallicBadgeSpec {
    MetallicBadgeSpec {
        material: MetallicMaterial::AnodizedRoyalViolet,
        rank: 5,
        label: "✦ NCM",
        has_infinity_emblem: false,
        has_sheen: true,
        has_iridescence: true,
        glow_alpha: 0.36,
        metal_bands: [0xF0E6FF, 0x9B7BFF, 0x3A1D7A, 0xD8C4FF],
        border_hex: 0xC8B2FF,
        ink_hex: 0xFDFBFF,
        glow_hex: 0x9B7BFF,
    }
}

/// Resolves a [`CloudPlanTier`] to its strictly progressive [`MetallicBadgeSpec`].
///
/// Rank ordering is strictly increasing with plan tier:
/// `FreeLocal (0) < ProCloud (2) < TeamPower (3) < EnterpriseSwiss (4) < Unlimited (5)`.
pub fn metallic_spec_for_plan(plan: CloudPlanTier, mode: ThemeMode) -> MetallicBadgeSpec {
    match plan {
        CloudPlanTier::FreeLocal => spec_for_material(MetallicMaterial::MatteSlate, "Free", mode),
        CloudPlanTier::ProCloud => {
            spec_for_material(MetallicMaterial::BrushedSilverTitanium, "Pro Cloud", mode)
        }
        CloudPlanTier::TeamPower => {
            spec_for_material(MetallicMaterial::AnodizedCobalt, "Team", mode)
        }
        CloudPlanTier::EnterpriseSwiss => {
            spec_for_material(MetallicMaterial::AnodizedRoyalViolet, "Enterprise", mode)
        }
        CloudPlanTier::Unlimited => spec_for_material(
            MetallicMaterial::IridescentObsidianPlatinum,
            "Unlimited",
            mode,
        ),
    }
}

/// Builds a crisp closed vector Bernoulli lemniscate (`∞`) path via GPUI `PathBuilder::stroke`.
fn build_infinity_path(
    bounds: Bounds<Pixels>,
    stroke_width: Pixels,
    y_offset: Pixels,
) -> Option<gpui::Path<Pixels>> {
    let w = f32::from(bounds.size.width);
    let h = f32::from(bounds.size.height);
    if w <= 2.0 || h <= 2.0 {
        return None;
    }
    let cx = f32::from(bounds.left()) + w * 0.5;
    let cy = f32::from(bounds.top()) + h * 0.5 + f32::from(y_offset);
    let half_w = (w * 0.44).max(3.5);
    let half_h = (h * 0.40).max(2.2);

    let mut builder = PathBuilder::stroke(stroke_width);
    let steps = 40usize;
    for i in 0..=steps {
        let theta = (i as f32 / steps as f32) * TAU;
        let sin_t = theta.sin();
        let cos_t = theta.cos();
        let denom = 1.0 + sin_t * sin_t;
        let x = cx + half_w * (cos_t / denom);
        let y = cy + half_h * (1.85 * sin_t * cos_t / denom);
        let pt = point(px(x), px(y));
        if i == 0 {
            builder.move_to(pt);
        } else {
            builder.line_to(pt);
        }
    }
    builder.close();
    builder.build().ok()
}

/// Paints the brushed metal background, bevel edges, and pointer-reactive iridescent sheen
/// clipped cleanly to the rounded pill bounds.
fn paint_metallic_pill_surface(
    bounds: Bounds<Pixels>,
    spec: MetallicBadgeSpec,
    hover: PlanBadgeHoverState,
    window: &mut Window,
) {
    let w = f32::from(bounds.size.width);
    let h = f32::from(bounds.size.height);
    if w <= 1.0 || h <= 1.0 {
        return;
    }
    let radius_f = h * 0.5;
    let radius = px(radius_f);
    let corners = Corners::all(radius);
    let [top_hex, mid_hex, low_hex, edge_hex] = spec.metal_bands;

    // 1. Base brushed metal vertical band gradient (dark anodized obsidian or polished metal).
    let base_angle = if hover.hovered && spec.has_sheen {
        162.0 + (hover.hover_x - 0.5) * 28.0
    } else {
        168.0
    };
    let top_stop: Hsla = if spec.has_iridescence && hover.hovered {
        let irid = sample_iridescent_rgb(hover.phase + hover.hover_x * 0.45);
        rgb_alpha(irid, 0.30).into()
    } else {
        rgb(top_hex).into()
    };

    window.paint_quad(PaintQuad {
        bounds,
        corner_radii: corners,
        background: linear_gradient(
            base_angle,
            linear_color_stop(rgb(mid_hex), 0.0),
            linear_color_stop(rgb(low_hex), 1.0),
        ),
        border_widths: Edges::default(),
        border_color: gpui::transparent_black(),
        border_style: Default::default(),
    });

    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        // 2. Upper brushed highlight band (gives 3D horizontal metallic reflection).
        let upper_h = (h * 0.48).max(1.0);
        let upper_bounds = Bounds::new(bounds.origin, size(bounds.size.width, px(upper_h)));
        window.paint_quad(PaintQuad {
            bounds: upper_bounds,
            corner_radii: Corners {
                top_left: radius,
                top_right: radius,
                bottom_right: px(0.0),
                bottom_left: px(0.0),
            },
            background: linear_gradient(
                180.0,
                linear_color_stop(
                    if spec.has_iridescence {
                        hex_alpha(top_hex, if hover.hovered { 0.85 } else { 0.72 })
                    } else {
                        hex_alpha(top_hex, if spec.rank == 0 { 0.45 } else { 0.72 })
                    },
                    0.0,
                ),
                linear_color_stop(hex_alpha(mid_hex, 0.0), 1.0),
            ),
            border_widths: Edges::default(),
            border_color: gpui::transparent_black(),
            border_style: Default::default(),
        });

        // 3. Fine horizontal brushed metal grain striations (skipped on matte Free tier).
        if spec.has_sheen {
            let grain_alpha = if spec.has_iridescence { 0.08 } else { 0.11 };
            let mut y = 2.0_f32;
            let mut idx = 0usize;
            while y < h - 2.0 {
                let c = if idx.is_multiple_of(2) {
                    hex_alpha(edge_hex, grain_alpha)
                } else {
                    rgba(0x00000018)
                };
                window.paint_quad(fill(
                    Bounds::new(
                        point(bounds.left(), bounds.top() + px(y)),
                        size(bounds.size.width, px(1.0)),
                    ),
                    c,
                ));
                y += 2.5;
                idx += 1;
            }
        }

        // 4. Resting subtle iridescent sheen for Unlimited (silver -> purple -> electric blue).
        if spec.has_iridescence {
            let drift = if hover.hovered {
                (hover.phase + hover.hover_x * 0.55).rem_euclid(1.0)
            } else {
                0.14
            };
            let c_left = sample_iridescent_rgb(drift);
            let c_right = sample_iridescent_rgb(drift + 0.36);
            let band_alpha = if hover.hovered { 0.34 } else { 0.13 };

            window.paint_quad(PaintQuad {
                bounds,
                corner_radii: corners,
                background: linear_gradient(
                    112.0 + (hover.hover_x - 0.5) * 32.0,
                    linear_color_stop(rgb_alpha(c_left, band_alpha), 0.0),
                    linear_color_stop(rgb_alpha(c_right, band_alpha * 0.92), 1.0),
                ),
                border_widths: Edges::default(),
                border_color: gpui::transparent_black(),
                border_style: Default::default(),
            });

            // Pointer-tracking gliding specular ribbon across the obsidian metal.
            let sheen_center = if hover.hovered {
                let orbit = (hover.phase * 1.4 - 0.2).rem_euclid(1.4) - 0.2;
                (hover.hover_x * 0.65 + orbit * 0.35).clamp(-0.1, 1.1)
            } else {
                0.32
            };
            let sheen_w = (w * 0.44).max(18.0);
            let sheen_left = f32::from(bounds.left()) + sheen_center * w - sheen_w * 0.5;
            let sheen_bounds = Bounds::new(
                point(px(sheen_left), bounds.top()),
                size(px(sheen_w), bounds.size.height),
            );
            let sheen_mid = sample_iridescent_rgb(drift + 0.18);
            let sheen_peak_alpha = if hover.hovered { 0.46 } else { 0.16 };
            window.paint_quad(PaintQuad {
                bounds: sheen_bounds,
                corner_radii: Corners::default(),
                background: linear_gradient(
                    95.0,
                    linear_color_stop(rgb_alpha(sheen_mid, 0.0), 0.0),
                    linear_color_stop(rgb_alpha(sheen_mid, sheen_peak_alpha), 0.52),
                ),
                border_widths: Edges::default(),
                border_color: gpui::transparent_black(),
                border_style: Default::default(),
            });
            let _ = top_stop;
        } else if spec.has_sheen {
            // Pointer-reactive metallic glint band for Starter / Pro / Team / Enterprise.
            let center = if hover.hovered {
                (hover.hover_x * 0.7 + ((hover.phase * 1.2).rem_euclid(1.0)) * 0.3).clamp(0.0, 1.0)
            } else {
                0.26
            };
            let sheen_w = (w * 0.38).max(14.0);
            let sheen_left = f32::from(bounds.left()) + center * w - sheen_w * 0.5;
            let alpha = if hover.hovered {
                0.36
            } else if spec.rank >= 3 {
                0.18
            } else {
                0.12
            };
            window.paint_quad(PaintQuad {
                bounds: Bounds::new(
                    point(px(sheen_left), bounds.top()),
                    size(px(sheen_w), bounds.size.height),
                ),
                corner_radii: Corners::default(),
                background: linear_gradient(
                    102.0,
                    linear_color_stop(hex_alpha(edge_hex, 0.0), 0.0),
                    linear_color_stop(hex_alpha(edge_hex, alpha), 0.65),
                ),
                border_widths: Edges::default(),
                border_color: gpui::transparent_black(),
                border_style: Default::default(),
            });
        }

        // 5. Cut-metal top specular rim bevel + bottom edge depth shadow.
        let top_bevel_color: Hsla = if spec.has_iridescence {
            let rim_rgb = sample_iridescent_rgb(if hover.hovered {
                hover.phase + hover.hover_x * 0.35
            } else {
                0.08
            });
            rgb_alpha(rim_rgb, if hover.hovered { 0.88 } else { 0.55 }).into()
        } else if spec.has_sheen {
            hex_alpha(edge_hex, if hover.hovered { 0.80 } else { 0.52 }).into()
        } else {
            hex_alpha(edge_hex, 0.35).into()
        };
        window.paint_quad(fill(
            Bounds::new(
                point(bounds.left() + px(radius_f * 0.45), bounds.top() + px(0.5)),
                size(px((w - radius_f * 0.9).max(2.0)), px(1.0)),
            ),
            top_bevel_color,
        ));
        if spec.has_sheen {
            window.paint_quad(fill(
                Bounds::new(
                    point(
                        bounds.left() + px(radius_f * 0.45),
                        bounds.bottom() - px(1.2),
                    ),
                    size(px((w - radius_f * 0.9).max(2.0)), px(1.0)),
                ),
                rgba(0x00000042),
            ));
        }
    });

    // 6. Outer hairline metallic bezel border.
    let rim_color: Hsla = if spec.has_iridescence {
        let rim = sample_iridescent_rgb(if hover.hovered {
            hover.phase + 0.25 + hover.hover_x * 0.4
        } else {
            0.33
        });
        rgb_alpha(rim, if hover.hovered { 0.85 } else { 0.52 }).into()
    } else {
        hex_alpha(spec.border_hex, if hover.hovered { 0.92 } else { 0.72 }).into()
    };
    window.paint_quad(PaintQuad {
        bounds,
        corner_radii: corners,
        background: gpui::transparent_black().into(),
        border_widths: Edges::all(px(1.0)),
        border_color: rim_color,
        border_style: Default::default(),
    });
}

/// Paints the crisp vector `∞` lemniscate emblem for `Unlimited` badges.
fn render_infinity_emblem(size_preset: PlanBadgeSize, hover: PlanBadgeHoverState) -> AnyElement {
    let (w, h, stroke_w) = match size_preset {
        PlanBadgeSize::Compact => (13.0_f32, 8.5_f32, 1.45_f32),
        PlanBadgeSize::Regular => (15.5_f32, 10.0_f32, 1.65_f32),
    };
    canvas(
        |_bounds, _window, _cx| (),
        move |bounds, _, window, _cx| {
            // Subtle engraved dark shadow pass below the figure-8 curve.
            if let Some(shadow) = build_infinity_path(bounds, px(stroke_w), px(0.6)) {
                window.paint_path(shadow, rgba(0x00000068));
            }
            // Primary brushed platinum -> Eigna purple -> electric blue gradient stroke.
            if let Some(primary) = build_infinity_path(bounds, px(stroke_w), px(0.0)) {
                let phase = if hover.hovered {
                    hover.phase + hover.hover_x * 0.5
                } else {
                    0.06
                };
                let c0 = sample_iridescent_rgb(phase);
                let c1 = sample_iridescent_rgb(phase + 0.34);
                let paint = linear_gradient(
                    90.0 + (hover.hover_x - 0.5) * 40.0,
                    linear_color_stop(rgb_alpha(c0, 1.0), 0.0),
                    linear_color_stop(rgb_alpha(c1, 1.0), 1.0),
                );
                window.paint_path(primary, paint);
            }
            // Top micro-specular glint on the upper curve rim.
            if let Some(glint) = build_infinity_path(bounds, px(0.55), px(-0.35)) {
                window.paint_path(
                    glint,
                    rgb_alpha(IRIDESCENT_SILVER, if hover.hovered { 0.85 } else { 0.48 }),
                );
            }
        },
    )
    .w(px(w))
    .h(px(h))
    .flex_shrink_0()
    .into_any_element()
}

/// Renders a non-interactive (or preview-state) metallic badge for a given [`MetallicBadgeSpec`].
pub fn render_metallic_badge_static(
    id: impl Into<SharedString>,
    spec: MetallicBadgeSpec,
    size_preset: PlanBadgeSize,
    hover: PlanBadgeHoverState,
) -> AnyElement {
    let (px_h, py_v, font_px) = match size_preset {
        PlanBadgeSize::Compact => (px(7.5), px(2.0), px(10.0)),
        PlanBadgeSize::Regular => (px(9.5), px(2.5), px(11.0)),
    };

    let mut pill = div()
        .id(id.into())
        .relative()
        .flex_shrink_0()
        .overflow_hidden()
        .rounded_full()
        .px(px_h)
        .py(py_v)
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(
            canvas(
                |_bounds, _window, _cx| (),
                move |bounds, _, window, _cx| {
                    paint_metallic_pill_surface(bounds, spec, hover, window);
                },
            )
            .absolute()
            .inset_0(),
        );

    if spec.glow_alpha > 0.0 {
        let glow_rgb = if spec.has_iridescence && hover.hovered {
            let (r, g, b) = sample_iridescent_rgb(hover.phase + hover.hover_x * 0.45);
            rgb_alpha((r, g, b), (spec.glow_alpha * 1.45).min(0.60))
        } else {
            let boost = if hover.hovered { 1.45 } else { 1.0 };
            hex_alpha(spec.glow_hex, (spec.glow_alpha * boost).min(0.55))
        };
        pill = pill.shadow(vec![BoxShadow {
            color: glow_rgb.into(),
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(if hover.hovered { 10.0 } else { 5.5 }),
            spread_radius: px(if hover.hovered { 0.8 } else { 0.0 }),
        }]);
    }

    if spec.has_infinity_emblem {
        pill = pill.child(render_infinity_emblem(size_preset, hover));
    }

    pill.child(
        div()
            .relative()
            .whitespace_nowrap()
            .text_size(font_px)
            .line_height(px(f32::from(font_px) + 3.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(spec.ink_hex))
            .child(spec.label),
    )
    .into_any_element()
}

/// Renders an interactive metallic plan badge wired to `EignaBotsShell` hover + pointer tracking.
pub fn render_plan_badge(
    id: impl Into<SharedString>,
    plan: CloudPlanTier,
    size_preset: PlanBadgeSize,
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let badge_id: SharedString = id.into();
    let spec = metallic_spec_for_plan(plan, theme.mode);
    let hover = shell.plan_badge_hover_state(badge_id.as_ref());
    let bounds_cell: Rc<RefCell<Option<Bounds<Pixels>>>> = Rc::new(RefCell::new(None));
    let bounds_for_canvas = bounds_cell.clone();
    let bounds_for_move = bounds_cell.clone();

    let (px_h, py_v, font_px) = match size_preset {
        PlanBadgeSize::Compact => (px(7.5), px(2.0), px(10.0)),
        PlanBadgeSize::Regular => (px(9.5), px(2.5), px(11.0)),
    };

    let id_for_hover = badge_id.clone();
    let id_for_move = badge_id.clone();

    let mut pill = div()
        .id(badge_id)
        .relative()
        .flex_shrink_0()
        .overflow_hidden()
        .rounded_full()
        .px(px_h)
        .py(py_v)
        .flex()
        .items_center()
        .gap(px(4.0))
        .on_hover(cx.listener(move |this, hovered: &bool, _window, cx| {
            this.set_plan_badge_hovered(id_for_hover.as_ref(), *hovered, cx);
        }))
        .on_mouse_move(
            cx.listener(move |this, ev: &gpui::MouseMoveEvent, _window, cx| {
                if let Some(b) = *bounds_for_move.borrow() {
                    let w = f32::from(b.size.width).max(1.0);
                    let h = f32::from(b.size.height).max(1.0);
                    let nx = ((f32::from(ev.position.x) - f32::from(b.left())) / w).clamp(0.0, 1.0);
                    let ny = ((f32::from(ev.position.y) - f32::from(b.top())) / h).clamp(0.0, 1.0);
                    this.update_plan_badge_pointer(id_for_move.as_ref(), nx, ny, cx);
                }
            }),
        )
        .child(
            canvas(
                move |bounds, _window, _cx| {
                    *bounds_for_canvas.borrow_mut() = Some(bounds);
                },
                move |bounds, _, window, _cx| {
                    paint_metallic_pill_surface(bounds, spec, hover, window);
                },
            )
            .absolute()
            .inset_0(),
        );

    if spec.glow_alpha > 0.0 {
        let glow_rgb = if spec.has_iridescence && hover.hovered {
            let (r, g, b) = sample_iridescent_rgb(hover.phase + hover.hover_x * 0.45);
            rgb_alpha((r, g, b), (spec.glow_alpha * 1.45).min(0.60))
        } else {
            let boost = if hover.hovered { 1.45 } else { 1.0 };
            hex_alpha(spec.glow_hex, (spec.glow_alpha * boost).min(0.55))
        };
        pill = pill.shadow(vec![BoxShadow {
            color: glow_rgb.into(),
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(if hover.hovered { 10.0 } else { 5.5 }),
            spread_radius: px(if hover.hovered { 0.8 } else { 0.0 }),
        }]);
    }

    if spec.has_infinity_emblem {
        pill = pill.child(render_infinity_emblem(size_preset, hover));
    }

    pill.child(
        div()
            .relative()
            .whitespace_nowrap()
            .text_size(font_px)
            .line_height(px(f32::from(font_px) + 3.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(spec.ink_hex))
            .child(spec.label),
    )
    .into_any_element()
}

/// Renders a calm ice-blue zero-card Trial countdown pill (`Pro Trial · 30d left`).
/// Designed to stay quiet and non-nagging across dark and light modes.
pub fn render_trial_badge(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    size_preset: PlanBadgeSize,
    theme: &EignaBotsTheme,
) -> AnyElement {
    let (px_h, py_v, font_px) = match size_preset {
        PlanBadgeSize::Compact => (px(7.5), px(2.0), px(10.0)),
        PlanBadgeSize::Regular => (px(9.5), px(2.5), px(11.0)),
    };
    let (bg_col, border_col, ink_col) = match theme.mode {
        ThemeMode::Dark => (rgba(0x38bdf822), rgba(0x7dd3fc55), rgb(0xbfe8ff)),
        ThemeMode::Light => (rgba(0x0284c718), rgba(0x0284c744), rgb(0x0369a1)),
    };
    div()
        .id(id.into())
        .flex_shrink_0()
        .rounded_full()
        .px(px_h)
        .py(py_v)
        .bg(bg_col)
        .border_1()
        .border_color(border_col)
        .flex()
        .items_center()
        .gap(px(4.5))
        .child(
            div()
                .size(px(5.5))
                .rounded_full()
                .bg(ink_col)
                .flex_shrink_0(),
        )
        .child(
            div()
                .whitespace_nowrap()
                .text_size(font_px)
                .line_height(px(f32::from(font_px) + 3.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ink_col)
                .child(label.into()),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloud_plan_tiers_map_to_strictly_increasing_metallic_ranks() {
        let tiers = [
            CloudPlanTier::FreeLocal,
            CloudPlanTier::ProCloud,
            CloudPlanTier::TeamPower,
            CloudPlanTier::EnterpriseSwiss,
            CloudPlanTier::Unlimited,
        ];
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let specs: Vec<MetallicBadgeSpec> = tiers
                .iter()
                .map(|tier| metallic_spec_for_plan(*tier, mode))
                .collect();
            for pair in specs.windows(2) {
                assert!(
                    pair[0].rank < pair[1].rank,
                    "expected strictly increasing rank: {:?} vs {:?}",
                    pair[0].label,
                    pair[1].label
                );
                assert!(
                    pair[0].glow_alpha <= pair[1].glow_alpha,
                    "expected non-decreasing glow intensity: {:?} vs {:?}",
                    pair[0].label,
                    pair[1].label
                );
            }
            assert!(!specs[0].has_sheen, "FreeLocal stays quiet and unlit");
            assert_eq!(specs[0].glow_alpha, 0.0);
            assert!(specs[4].has_infinity_emblem);
            assert!(specs[4].has_iridescence);
            for non_unlimited in &specs[..4] {
                assert!(!non_unlimited.has_infinity_emblem);
                assert!(!non_unlimited.has_iridescence);
            }
        }
    }

    #[test]
    fn full_six_step_metallic_material_ladder_is_strictly_ordered() {
        let ladder = [
            (MetallicMaterial::MatteSlate, "Free"),
            (MetallicMaterial::BrushedGraphite, "Starter"),
            (MetallicMaterial::BrushedSilverTitanium, "Pro"),
            (MetallicMaterial::AnodizedCobalt, "Team"),
            (MetallicMaterial::AnodizedRoyalViolet, "Enterprise"),
            (MetallicMaterial::IridescentObsidianPlatinum, "Unlimited"),
        ];
        let specs: Vec<MetallicBadgeSpec> = ladder
            .iter()
            .map(|(mat, lbl)| spec_for_material(*mat, lbl, ThemeMode::Dark))
            .collect();
        for (expected_rank, spec) in specs.iter().enumerate() {
            assert_eq!(spec.rank as usize, expected_rank);
        }
        assert!(specs.last().unwrap().has_infinity_emblem);
    }

    #[test]
    fn iridescent_rgb_spans_silver_purple_and_electric_blue_smoothly() {
        assert_eq!(sample_iridescent_rgb(0.0), IRIDESCENT_SILVER);
        assert_eq!(sample_iridescent_rgb(1.0 / 3.0), IRIDESCENT_PURPLE);
        assert_eq!(sample_iridescent_rgb(2.0 / 3.0), IRIDESCENT_BLUE);
        assert_eq!(sample_iridescent_rgb(1.0), IRIDESCENT_SILVER);

        // Midpoint between silver and purple stays cleanly within channel bounds.
        let mid_sp = sample_iridescent_rgb(1.0 / 6.0);
        assert!(mid_sp.0 >= IRIDESCENT_PURPLE.0 && mid_sp.0 <= IRIDESCENT_SILVER.0);
        assert!(mid_sp.2 >= IRIDESCENT_SILVER.2 && mid_sp.2 <= IRIDESCENT_PURPLE.2);

        // Midpoint between purple and blue stays cleanly within channel bounds.
        let mid_pb = sample_iridescent_rgb(0.5);
        assert!(mid_pb.0 >= IRIDESCENT_BLUE.0 && mid_pb.0 <= IRIDESCENT_PURPLE.0);
        assert!(mid_pb.1 >= IRIDESCENT_PURPLE.1 && mid_pb.1 <= IRIDESCENT_BLUE.1);
        assert_eq!(mid_pb.2, 0xFF);

        // Handles negative / wrapped / NaN inputs cleanly without panicking.
        assert_eq!(sample_iridescent_rgb(-1.0 / 3.0), IRIDESCENT_BLUE);
        assert_eq!(sample_iridescent_rgb(f32::NAN), IRIDESCENT_SILVER);
    }
}
