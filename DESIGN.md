---
name: Eigna Bots Design System
system: Interference
version: 1.0
targets:
  - desktop-gpui
  - mobile
fonts:
  ui: Onest
  mono: IBM Plex Mono
status: active
---

# Eigna Bots Design System

## Overview

Eigna Bots is the native desktop (`desktop-gpui`) and mobile (`mobile`) workspace for Eigna Bots. Its visual language fuses the Eigna brand system (**Interference v1.0**) with calm architectural software craft: monochrome graphite and white planes, precise 1 px hairlines, disciplined spatial rhythm, and zero decorative clutter.

- **North star**: "AI of your own, Bots of your own"
- **System principle**: Layer A is the shared base. Layer B is your work. Light passes only where both align.
- **Tactile rule**: Quiet surfaces, high-contrast primary actions, 1 px borders over heavy drop shadows, and restrained status accents that always appear paired with a word.

## Colors

No violet, no neon, no rainbow, and no decorative gradients.

### Dark Mode (Graphite Ground)

Four-step surface elevation ladder:

| Role | Token | Value | Usage |
| :--- | :--- | :--- | :--- |
| Ground | `canvas` | `#0D0E10` | Main workspace stage and login stage |
| Chrome | `surface_1` (`rail`) | `#14161A` | Left sidebar, window chrome, card base |
| Elevated | `surface_2` (`surface`, `raised`) | `#1B1D21` | Floating composer, popovers, primary cards |
| Interactive | `surface_3` (`sunk`) | `#23262B` | Hover surfaces, active sidebar pill, recessed controls |

Four-tier ink hierarchy:

| Tier | Token | Value | Usage |
| :--- | :--- | :--- | :--- |
| Tier 1 | `ink` | `#FFFFFF` | Primary copy, headlines, active labels |
| Tier 2 | `soft` | `#D5D8DC` | Secondary body copy, descriptions, Silver accents |
| Tier 3 | `muted` | `#8E939C` | Metadata, timestamps, inactive nav labels |
| Tier 4 | `ink_faint` | `#636871` | Placeholders, disabled cues, subtle dividers |

Hairline borders:

| Weight | Token | Value | Usage |
| :--- | :--- | :--- | :--- |
| Subtle | `hairline_subtle` | `rgba(255, 255, 255, 0.08)` | Sidebar divider, inner rows, subtle card edges |
| Default | `line` | `rgba(255, 255, 255, 0.12)` | Standard cards, floating composer, inputs |
| Strong | `line_strong` | `rgba(255, 255, 255, 0.20)` | Focused controls, popovers, interactive outlines |

Monochrome action accent: `accent #FFFFFF` with `accent_ink #0D0E10`.

### Light Mode (White Ground)

Four-step surface elevation ladder:

| Role | Token | Value | Usage |
| :--- | :--- | :--- | :--- |
| Ground | `canvas` | `#FFFFFF` | Main workspace stage and login stage |
| Chrome | `surface_1` (`rail`) | `#F7F8FA` | Left sidebar, window chrome, card base |
| Elevated | `surface_2` (`surface`) | `#F2F3F5` | Mist panels, floating composer, secondary cards |
| Interactive | `surface_3` (`sunk`) | `#E8EAEE` | Hover surfaces, active sidebar pill, recessed controls |
| Sheet | `raised` | `#FFFFFF` | Popovers and elevated overlays |

Four-tier ink hierarchy:

| Tier | Token | Value | Usage |
| :--- | :--- | :--- | :--- |
| Tier 1 | `ink` | `#0D0E10` | Primary copy, headlines, Graphite text |
| Tier 2 | `soft` | `#3A3E45` | Secondary body copy, descriptions |
| Tier 3 | `muted` | `#6B7079` | Slate metadata, timestamps, inactive labels |
| Tier 4 | `ink_faint` | `#8C919B` | Placeholders, subtle cues |

Hairline borders:

| Weight | Token | Value | Usage |
| :--- | :--- | :--- | :--- |
| Subtle | `hairline_subtle` | `rgba(13, 14, 16, 0.08)` | Sidebar divider, inner rows, subtle card edges |
| Default | `line` | `rgba(13, 14, 16, 0.12)` | Standard cards, floating composer, inputs |
| Strong | `line_strong` | `rgba(13, 14, 16, 0.22)` | Focused controls, popovers, interactive outlines |

Monochrome action accent: `accent #0D0E10` with `accent_ink #FFFFFF`.

### Interference Status Tokens

Status colors are strictly semantic and must always be paired with an explicit word or label. Never use a status tint as decoration.

| Signal | Meaning | Core Hue | Light Chip (`bg` / `ink`) | Dark Chip (`bg` / `ink`) |
| :--- | :--- | :--- | :--- | :--- |
| **Ice** | Released, active info, unread | `#9DB6CC` | `#EAF1F7` / `#3E5A73` | `rgba(157, 182, 204, 0.14)` (`#1C232A`) / `#9DB6CC` |
| **Mineral** | Ready, learning, protected, local only | `#93ADA4` | `#E7EFEC` / `#3F5A52` | `rgba(147, 173, 164, 0.15)` (`#1B2421`) / `#93ADA4` |
| **Sand** | Held, approval needed, warming | `#B9A68C` | `#F2ECE3` / `#6B5A43` | `rgba(185, 166, 140, 0.15)` (`#24201B`) / `#B9A68C` |
| **Oxide** | Rolled back, error, live recording | `#C08E85` | `#F4E9E6` / `#7A3F35` | `rgba(192, 142, 133, 0.16)` (`#271D1B`) / `#C08E85` |

## Typography

### Font Families

- **Primary UI**: `Onest` bundled as four static weights (`400 Regular`, `500 Medium`, `600 SemiBold`, `700 Bold`). Never rely on variable-font weight synthesis.
- **Technical and Tabular Numerals**: `IBM Plex Mono` (with native platform monospace fallback when unbundled) for recording timers, transcript timestamps, SHA-256 fingerprints, protocol URIs, and install commands.

### Case and Tracking Rules

- **Sentence case everywhere**: never use ALL CAPS labels and never add positive letter tracking to labels or pills.
- **Optical headline tracking**: apply slight negative tracking (`-0.02em`) to display and page titles (`22 px` and up) for architectural tightness.

### Type Scale

| Role | Size / Line Height | Weight | Usage |
| :--- | :--- | :--- | :--- |
| Stage Title | `42 px / 48 px` | SemiBold (`600`) | Minimal login wordmark |
| Home Headline | `26 px / 32 px` | SemiBold (`600`) | Workspace prompt header |
| Page Title | `22 px / 28 px` | SemiBold (`600`) | View headers (Transcribe, Shared VM, Settings) |
| Section Title | `15 px / 20 px` | SemiBold (`600`) | Card headings and inspector titles |
| Body | `14 px / 22 px` | Regular (`400`) | Chat messages and primary prose |
| Compact | `13 px / 19 px` | Regular (`400`) / Medium (`500`) | Descriptions, list titles, controls |
| Pill & Meta | `12 px / 16 px` | Medium (`500`) | Buttons, chips, nav items, timestamps |
| Micro | `11 px / 15 px` | Medium (`500`) | Badges, tier labels, monospace timings |

## Layout & Whitespace

- **Baseline unit**: `8 px` spatial grid (`4, 8, 12, 16, 20, 24, 32`).
- **Desktop shell**: `280 px` fixed sidebar on `surface_1`, separated by a crisp `1 px` hairline right border (`hairline_subtle`) from the main stage on `canvas`.
- **Reading measure**: `640 px` centered max width for Home and Chat threads; `740 px` centered max width for structured workspace views (Transcribe, Shared VM, Settings, Models).
- **Responsive floor**: Every screen works cleanly from `360 px` wide up with zero horizontal scroll. Never use fixed pixel offsets to force screenshot parity.

## Elevation & Depth

- Communicate hierarchy through the four-step surface ladder (`canvas` -> `surface_1` -> `surface_2` -> `surface_3`) and crisp `1 px` hairlines (`hairline_subtle`, `line`, `line_strong`).
- Avoid muddy or heavy drop shadows on cards, composers, and chrome. Reserve subtle elevation lift strictly for transient floating overlays (the model/effort popover and inspector dialog), always bordered by `line_strong`.

## Shapes & Radius Scale

| Surface | Radius | Notes |
| :--- | :--- | :--- |
| Code snippets and timestamps | `6 px` | Tabular mono chips |
| Inputs and inner rows | `8 px` to `10 px` | Crisp nested geometry |
| Cards and workspace panels | `12 px` | Standard container corner |
| Floating composer and popovers | `16 px` to `18 px` | Primary interactive anchor |
| Buttons, tabs, and status pills | `999 px` | Full pill silhouette |

## Signature Components

1. **Minimal Login Stage**: Centered on `canvas` with abundant empty space, pairing the monochrome emblem + `"Eigna Bots"` (`42 px`) + `"AI of your own, Bots of your own"` subtitle (`16 px`) + a single monochrome pill action (`"Sign in →"`). Browser waiting and workspace admin approval states render inline on `surface_2` with a `1 px` hairline border.
2. **Floating Pill Composer**: Anchored cleanly at the bottom of Home and Chat on `surface_2` with a `1 px` `line` border that tightens to `line_strong` on hover or focus. Left utility row carries `+` attach and `Mic · Dictate` (`Oxide` live timer pill while capturing). Right anchor carries the circular monochrome `↑` send trigger.
3. **Top-Right Per-Bot Model and Effort Picker**: Compact `[icon] Model · Effort ▾` pill in the chat header (`surface_2` with `line` border, `surface_3` hover). Clicking opens a crisp anchored popover listing Eigna models, external harnesses, and the four-pill segmented reasoning effort row (`Off | Low | Medium | High`).
4. **Quiet Sidebar**: `surface_1` rail bounded by a `1 px` `hairline_subtle` right border. Active conversation and navigation rows step cleanly to `surface_3` with a `1 px` `hairline_subtle` outline. Bottom footer groups workspace identity, `Eigna only` toggle, and Light/Dark switch without visual noise.
5. **Local Transcribe and Privacy Shield Pills**: Always carry explicit status words. `eigna-transcribe-local-v1 · Local only` and `Protected` use **Mineral**; `Approval needed` and `Warming` use **Sand**; active `Recording locally` pill uses **Oxide** with tabular monospace elapsed time; unread and active info cues use **Ice**.

## Motion

- **Rule**: Calm, eased motion only. Nothing bounces and nothing flashes.
- **Brand figure**: Subtle rotational turn (`0` to `2` degrees over `4 s`, eased in and out) and `600 ms` settle on gate completion.
- **Interface states**: Crisp micro transitions (`120 ms` to `180 ms`) limited to surface background and hairline border tone.
- **Reduced motion**: Render static lit states with zero continuous animation.

## Do's and Don'ts

### Do
- Keep monochrome Graphite and White planes dominant so work and Bot output stay legible.
- Use `1 px` hairlines and surface stepping instead of heavy blurred shadows.
- Pair every Interference status tint (`Ice`, `Mineral`, `Sand`, `Oxide`) with an explicit word.
- Use sentence case across every heading, button, badge, and field label.
- Use tabular monospace for timers, timestamps, SHA-256 fingerprints, and protocol URIs.
- Use the word `plugin` in every interface and spec.

### Don't
- Never use violet, neon colors, saturated glows, or rainbow gradients.
- Never place a Bot character outside Eigna Bots (`eigna-bots`).
- Never name a third-party AI maker, base model, or GPU provider in public UI copy.
- Never use pre-release tags or double dashes in prose.
- Never display raw private key material without an explicit Passkey verification gate and automatic hide timeout.
