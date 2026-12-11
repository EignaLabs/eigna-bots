//! Strict SemVer "What's New" Feature Spotlight Modal gate (Minor `x.Y.0` and Major `X.0.0`
//! releases ONLY) and chronological Release Changelog catalog.
//!
//! Patch hotfixes (`x.y.Z` where `Z > 0`) MUST NEVER trigger the modal and appear exclusively in
//! the full Release Changelog viewer.

use crate::theme::{
    WHATS_NEW_V0_16_0_HERO_PATH, WHATS_NEW_V0_17_0_HERO_PATH, WHATS_NEW_V0_18_0_HERO_PATH,
    WHATS_NEW_V0_19_0_HERO_PATH, WHATS_NEW_V0_20_0_HERO_PATH, WHATS_NEW_V0_21_0_HERO_PATH,
    WHATS_NEW_V0_22_0_HERO_PATH, WHATS_NEW_V0_23_0_HERO_PATH, WHATS_NEW_V0_24_0_HERO_PATH,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeatureHighlight {
    pub icon_path: &'static str,
    pub title: &'static str,
    pub detail: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeatureSpotlight {
    pub version: &'static str,
    pub eyebrow: &'static str,
    pub headline: &'static str,
    pub summary: &'static str,
    pub hero_asset_path: &'static str,
    pub primary_cta_label: &'static str,
    pub highlights: &'static [FeatureHighlight],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseKind {
    Feature,
    Fix,
}

impl ReleaseKind {
    pub fn badge_label(self) -> &'static str {
        match self {
            Self::Feature => "Feature",
            Self::Fix => "Fix",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReleaseChangelogEntry {
    pub version: &'static str,
    pub date: &'static str,
    pub kind: ReleaseKind,
    pub title: &'static str,
    pub bullets: &'static [&'static str],
}

const V0_24_0_HIGHLIGHTS: &[FeatureHighlight] = &[
    FeatureHighlight {
        icon_path: "icons/sparkles.svg",
        title: "Joined Cross-Harness Memory & Founder Secretary Bot",
        detail: "Auto-import your local Claude Code, Codex, AGY, Cursor, and ChatGPT history into a per-account encrypted Second Brain and benchmark Own Model vs Massive Context live.",
    },
    FeatureHighlight {
        icon_path: "icons/plugin-telegram.svg",
        title: "Gated Telegram Full-History Scanner with Live Progress",
        detail: "Pair Telegram with our standard pairing flow to unlock local sealed full-history scanning from day 1, extracting forgotten commitments and action items automatically.",
    },
    FeatureHighlight {
        icon_path: "icons/globe.svg",
        title: "LinkedIn Contact Map & Second-Brain Task Dashboard",
        detail: "Cross-map LinkedIn Connections.csv onto your Telegram contacts to flag career changes, browse clustered Investors, Clients, Team, and Partners nodes in Canvas, and check off follow-ups.",
    },
    FeatureHighlight {
        icon_path: "icons/mic.svg",
        title: "Granola-Style Call Listener & Structured Notetaker",
        detail: "Click Listen to call during Google Meet, Zoom, WhatsApp, or Telegram calls to transcribe and summarize Key Points, Decisions, Commitments, and Follow-Up Tasks automatically.",
    },
];

const V0_23_0_HIGHLIGHTS: &[FeatureHighlight] = &[
    FeatureHighlight {
        icon_path: "icons/image.svg",
        title: "Rich Clipboard Asset Paste with Inline Previews",
        detail: "Paste images, videos, audio clips, and documents straight from the clipboard on macOS, Windows, Linux, iOS, and Android with crisp inline thumbnails, play/audio badges, file sizes, and 1-click removal.",
    },
    FeatureHighlight {
        icon_path: "icons/paperclip.svg",
        title: "Copy Media & Files Straight from Chat",
        detail: "Copy attached images and generated media right back to your OS clipboard with one click so assets move seamlessly between Eigna Bots and your other apps.",
    },
    FeatureHighlight {
        icon_path: "icons/message-square.svg",
        title: "Full Conversation Selection & Sanitized Copy",
        detail: "Select and copy across every message, code block, and table with Cmd/Ctrl+A and Cmd/Ctrl+C on Desktop or 1-tap Copy conversation on iOS and Android.",
    },
    FeatureHighlight {
        icon_path: "icons/bot.svg",
        title: "Instant Create-Bot-From-Model Switching",
        detail: "Creating a new Bot from Models now switches the active thread, chat header, composer, and Devices panel atomically to your new Bot.",
    },
];

const V0_22_0_HIGHLIGHTS: &[FeatureHighlight] = &[
    FeatureHighlight {
        icon_path: "icons/laptop.svg",
        title: "Tailscale Computer Bridge on Mobile",
        detail: "Enable Remote Mobile Access in Desktop Settings to pair your Mac or Windows over Tailscale and control your local Bots right from iOS or Android.",
    },
    FeatureHighlight {
        icon_path: "icons/users.svg",
        title: "Unified Per-Person Bots Across Organizations",
        detail: "Your Bots follow you across every organization you belong to, syncing cleanly from Desktop to Mobile while organization switching updates company models and themes.",
    },
    FeatureHighlight {
        icon_path: "icons/globe.svg",
        title: "Dedicated 3-Step Mobile Onboarding",
        detail: "Start in your language, choose Eigna Cloud Bots or pair your computer over Tailscale, and jump straight into your Bots with zero desktop-only steps.",
    },
    FeatureHighlight {
        icon_path: "icons/sparkles.svg",
        title: "Holographic Purple NCM Model Badge",
        detail: "NCM architecture models now shine with a signature metallic purple badge across Desktop, iOS, and Android.",
    },
];

const V0_21_0_HIGHLIGHTS: &[FeatureHighlight] = &[
    FeatureHighlight {
        icon_path: "icons/sparkles.svg",
        title: "Inline Candlestick Charts in Chat",
        detail: "View OHLC candle bars with Bid/Ask hairlines, 1.0%–5.0% Spread Guard bands, and forecast ranges right inside Bot replies.",
    },
    FeatureHighlight {
        icon_path: "icons/maximize-2.svg",
        title: "Interactive Canvas & Live Revisions",
        detail: "Click Open in Canvas on any chart, quoting config, or code block to inspect bars or lines and watch revisions refresh automatically.",
    },
    FeatureHighlight {
        icon_path: "icons/pencil.svg",
        title: "Targeted Change Requests",
        detail: "Focus any candle bar or line, toggle overlays, and send 1-click or custom change instructions straight to your active Bot.",
    },
    FeatureHighlight {
        icon_path: "icons/laptop.svg",
        title: "Lockstep Native iOS & Android Parity",
        detail: "Native SwiftUI Canvas charts on iOS and Jetpack Compose Canvas charts on Android with identical change-request sheets and EN/ES/DE packs.",
    },
];

const V0_20_0_HIGHLIGHTS: &[FeatureHighlight] = &[
    FeatureHighlight {
        icon_path: "icons/pencil.svg",
        title: "Native Figma & Blender Plugins",
        detail: "Inspect Figma files, design tokens, and live Blender 3D scenes while keeping comments and bpy scripts gated in Needs you.",
    },
    FeatureHighlight {
        icon_path: "icons/sparkles.svg",
        title: "Language-First Onboarding & Harness Setup",
        detail: "Start in your language and connect Claude Code, Codex, AGY, Cursor, Gemini CLI, or Ollama / LM Studio in one click.",
    },
    FeatureHighlight {
        icon_path: "icons/panel-left.svg",
        title: "Calm Default Workspace",
        detail: "The Bots sidebar starts hidden on first visit to reduce visual noise and opens anytime from the top-left button or Cmd/Ctrl+B.",
    },
    FeatureHighlight {
        icon_path: "icons/globe.svg",
        title: "Multi-Language i18n (EN · ES · DE)",
        detail: "Switch instantly between English, Español, and Deutsch in Settings using clean 1-JSON-per-language packs across Desktop, iOS, and Android.",
    },
];

const V0_19_0_HIGHLIGHTS: &[FeatureHighlight] = &[
    FeatureHighlight {
        icon_path: "icons/monitor.svg",
        title: "Instant Cloud microVM Clicks & Speed",
        detail: "Click, right-click, or scroll any awake Cloud VM immediately with crisp ring feedback, race-free frame updates, and 1-click VM speed upgrades.",
    },
    FeatureHighlight {
        icon_path: "icons/message-square.svg",
        title: "Native QR Channel Pairing",
        detail: "Link WhatsApp and Signal devices by scanning a native QR code directly inside Eigna Bots alongside Telegram Bot pairing.",
    },
    FeatureHighlight {
        icon_path: "icons/lock.svg",
        title: "Pairing Security & Sender Approvals",
        detail: "Control DM policy (Pairing, Allowlist, or Disabled), approve or dismiss 6-character sender codes, and keep Needs you outbound approval active.",
    },
    FeatureHighlight {
        icon_path: "icons/laptop.svg",
        title: "Lockstep Native iOS & Android Parity",
        detail: "CoreImage QR pairing on iOS, Jetpack Compose QR pairing on Android, and instant tap-to-click Cloud VM control across every device.",
    },
];

const V0_18_0_HIGHLIGHTS: &[FeatureHighlight] = &[
    FeatureHighlight {
        icon_path: "icons/plugin-google-workspace.svg",
        title: "Google Workspace & Multi-Account Gmail",
        detail: "Connect multiple labeled Gmail accounts, Calendar, Drive, and Sheets in one click with write actions held in Needs you.",
    },
    FeatureHighlight {
        icon_path: "icons/refresh-cw.svg",
        title: "24/7 Cloud Routines & Overnight History",
        detail: "Toggle 24/7 Cloud on any Bot or Group routine to run while offline and review overnight results on reconnect.",
    },
    FeatureHighlight {
        icon_path: "icons/plugin-whatsapp.svg",
        title: "Messaging, Creative, 1Password & MCP Presets",
        detail: "WhatsApp, Telegram, Signal, Zernio, X, Higgsfield, on-demand op:// secret resolution, and 1-click Streamable HTTP MCP presets.",
    },
    FeatureHighlight {
        icon_path: "icons/laptop.svg",
        title: "Native iOS & Android Apps + Billing Portal",
        detail: "Download native Eigna Bots mobile apps in Settings alongside zero-card Pro Trial status and self-serve Stripe billing.",
    },
];

const V0_17_0_HIGHLIGHTS: &[FeatureHighlight] = &[
    FeatureHighlight {
        icon_path: "icons/refresh-cw.svg",
        title: "Per-Bot & Group Routines",
        detail: "Schedule 24/7 autonomous routines directly inside each Bot or Group panel (Routines tab), synced across Desktop and Mobile.",
    },
    FeatureHighlight {
        icon_path: "icons/zap.svg",
        title: "1-Click Browser OAuth Plugins",
        detail: "Connect Gmail, GitHub, Slack, Linear, and Stripe directly in your browser with zero manual Client IDs or pasted tokens.",
    },
    FeatureHighlight {
        icon_path: "icons/sparkles.svg",
        title: "Edel Markets & Tail Imports",
        detail: "Finance & Trading plugin support plus tail-first large transcript importing in Settings -> Imports.",
    },
];

const V0_16_0_HIGHLIGHTS: &[FeatureHighlight] = &[
    FeatureHighlight {
        icon_path: "icons/audio-lines.svg",
        title: "Duplex Bot Voice & Voice Cloning",
        detail: "Speak live with Aria, Atlas, or clone your own voice per Bot in Settings.",
    },
    FeatureHighlight {
        icon_path: "icons/terminal.svg",
        title: "Bot Skills, Commands & / Autocomplete",
        detail: "Every Bot owns skills/ and commands/ folders and inherits host harness tools.",
    },
    FeatureHighlight {
        icon_path: "icons/bot.svg",
        title: "Models to Create Bot",
        detail: "Launch a pre-bound specialist Bot directly from any model card.",
    },
    FeatureHighlight {
        icon_path: "icons/code.svg",
        title: "Open Zed inside Cloud VMs",
        detail: "Launch open-source Zed right from the Cloud VM Screen toolbar.",
    },
];

pub const FEATURE_SPOTLIGHTS: &[FeatureSpotlight] = &[
    FeatureSpotlight {
        version: "0.24.0",
        eyebrow: "v0.24.0 · What's new",
        headline: "Secretary Bot: Second Brain, Contact Map & Call Notes",
        summary: "Unify your cross-harness memory, scan full Telegram history locally after standard pairing, cross-map LinkedIn career moves on an interactive Relationship Map, and capture Granola-style structured call notes.",
        hero_asset_path: WHATS_NEW_V0_24_0_HERO_PATH,
        primary_cta_label: "Got it",
        highlights: V0_24_0_HIGHLIGHTS,
    },
    FeatureSpotlight {
        version: "0.23.0",
        eyebrow: "v0.23.0 · What's new",
        headline: "Rich Clipboard Asset Paste & Full Conversation Selection",
        summary: "Copy and paste images, videos, audio, and documents from the clipboard on any device with crisp inline previews, copy assets straight out of chat, and enjoy reliable full-thread selection and instant Bot creation switching.",
        hero_asset_path: WHATS_NEW_V0_23_0_HERO_PATH,
        primary_cta_label: "Got it",
        highlights: V0_23_0_HIGHLIGHTS,
    },
    FeatureSpotlight {
        version: "0.22.0",
        eyebrow: "v0.22.0 · What's new",
        headline: "Mobile Tailscale Computer Bridge, Unified Bots & NCM Badges",
        summary: "Pair your Mac or Windows computer to Eigna Bots on iOS and Android over Tailscale, keep all your personal Bots synced across organizations, onboard in 3 mobile-native steps, and spot NCM models with a metallic purple badge.",
        hero_asset_path: WHATS_NEW_V0_22_0_HERO_PATH,
        primary_cta_label: "Got it",
        highlights: V0_22_0_HIGHLIGHTS,
    },
    FeatureSpotlight {
        version: "0.21.0",
        eyebrow: "v0.21.0 · What's new",
        headline: "Inline Candle Bars & Interactive Change-Request Canvas",
        summary: "Render crisp candlestick charts right inside chat with Bid/Ask, Spread Guard, and forecast overlays, then open any chart, strategy JSON, or document in Canvas to request targeted Bot changes.",
        hero_asset_path: WHATS_NEW_V0_21_0_HERO_PATH,
        primary_cta_label: "Got it",
        highlights: V0_21_0_HIGHLIGHTS,
    },
    FeatureSpotlight {
        version: "0.20.0",
        eyebrow: "v0.20.0 · What's new",
        headline: "Creative Plugins, Language-First Onboarding & Calm Workspace",
        summary: "Connect native Figma and Blender plugins with Needs you approval, onboard in English, Spanish, or German with 1-click harness setup, and start in a calm workspace.",
        hero_asset_path: WHATS_NEW_V0_20_0_HERO_PATH,
        primary_cta_label: "Got it",
        highlights: V0_20_0_HIGHLIGHTS,
    },
    FeatureSpotlight {
        version: "0.19.0",
        eyebrow: "v0.19.0 · What's new",
        headline: "Instant Cloud microVM Clicks & Native QR Channel Pairing",
        summary: "Control Cloud microVMs on the very first click with right-click support and race-free screen updates, and pair WhatsApp, Signal, and Telegram natively with QR codes and sender approval queues.",
        hero_asset_path: WHATS_NEW_V0_19_0_HERO_PATH,
        primary_cta_label: "Got it",
        highlights: V0_19_0_HIGHLIGHTS,
    },
    FeatureSpotlight {
        version: "0.18.0",
        eyebrow: "v0.18.0 · What's new",
        headline: "Google Workspace, 24/7 Cloud Routines & Messaging Suite",
        summary: "Connect multi-account Gmail, Calendar, Drive, Sheets, WhatsApp, Telegram, Signal, Zernio, X, Higgsfield, 1Password op:// secrets, and native mobile apps.",
        hero_asset_path: WHATS_NEW_V0_18_0_HERO_PATH,
        primary_cta_label: "Got it",
        highlights: V0_18_0_HIGHLIGHTS,
    },
    FeatureSpotlight {
        version: "0.17.0",
        eyebrow: "v0.17.0 · What's new",
        headline: "Bot & Group Routines + 1-Click Browser Plugins",
        summary: "Schedule 24/7 autonomous routines directly inside every Bot or Group and connect Gmail, GitHub, Slack, Linear, and Stripe in one click.",
        hero_asset_path: WHATS_NEW_V0_17_0_HERO_PATH,
        primary_cta_label: "Got it",
        highlights: V0_17_0_HIGHLIGHTS,
    },
    FeatureSpotlight {
        version: "0.16.0",
        eyebrow: "v0.16.0 · What's new",
        headline: "Duplex Bot Voice, Skills & Zed in Cloud VMs",
        summary: "Every Bot can now speak in its own persistent voice, run private skills and host slash commands, and open Zed live on Screen.",
        hero_asset_path: WHATS_NEW_V0_16_0_HERO_PATH,
        primary_cta_label: "Got it",
        highlights: V0_16_0_HIGHLIGHTS,
    },
];

pub const RELEASE_CHANGELOG: &[ReleaseChangelogEntry] = &[
    ReleaseChangelogEntry {
        version: "0.24.1",
        date: "2026-12-11",
        kind: ReleaseKind::Fix,
        title: "Native Pure-Rust Local Computer Harness Tools for All Eigna Models",
        bullets: &[
            "Ported the core pi / oh-my-pi local computer harness toolset (read with hashline anchors, write, hashline-safe edit, cross-OS bash, find, grep, and SSRF-safe web_fetch) to pure Rust inside Eigna Bots Desktop with zero Node.js dependency.",
            "Wired all 7 local harness tools directly into the Eigna native model tool-calling loop for This computer · Free Bots so eigna-base and company specialist models can inspect, edit, search, and run commands locally with live Activity cards.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.24.0",
        date: "2026-12-11",
        kind: ReleaseKind::Feature,
        title: "Secretary Bot (Founder & CEO): Joined Cross-Harness Memory, Contact Map & Call Notes",
        bullets: &[
            "Added per-account Joined Cross-Harness Memory auto-importing local Claude Code, Codex, AGY, Cursor, and ChatGPT sessions with an Own Model vs Massive Context benchmark proof card and Founder / CEO Secretary Bot template.",
            "Added mandatory Telegram pairing gate unlocking a local sealed full-history scanner with a live progress bar and automatic commitment extraction.",
            "Added LinkedIn Connections.csv cross-mapping with career-change detection, interactive clustered Contact & Relationship Map in Canvas, and checkable Second-Brain Follow-Ups across Desktop, iOS, and Android.",
            "Added Granola-style Call Listener & Structured Notetaker transcribing calls and summarizing Key Points, Decisions, Commitments, and Action Items via eigna-base.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.23.9",
        date: "2026-12-11",
        kind: ReleaseKind::Fix,
        title: "Cmd+A/Cmd+C Conversation Copy, Orchestrator Plugin Connect & Ephemeral Orchestrator",
        bullets: &[
            "Fixed Cmd+A / Ctrl+A and Cmd+C / Ctrl+C conversation select-all and clipboard copy across macOS, Windows, and Linux so an empty focused composer cleanly selects the full chat and copies sanitized conversation text.",
            "Enabled Orchestrator and Bots to launch real plugin OAuth and token connection flows when asked (for GitHub, Gmail, Google Calendar, Google Drive, Google Sheets, Google Workspace, Slack, and more) and stripped raw [CONNECT_PLUGIN: ...] directives from visible chat.",
            "Made Orchestrator Bot ephemeral across Desktop GPUI, iOS SwiftUI, and Android Compose: visible when creating your first Bot or during `+ -> New Bot`, and automatically hidden from the sidebar once your Bots exist.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.23.8",
        date: "2026-12-11",
        kind: ReleaseKind::Fix,
        title: "Clickable Link & Attachment Chips in Chat + Transient Error History Hygiene",
        bullets: &[
            "Fixed link and attachment chips under assistant messages on Desktop GPUI so clicking opens validated https:// and http:// URLs in your default browser and existing local files in their default OS app while rejecting unsafe schemes (javascript:, data:, vbscript:).",
            "Replaced the raw paperclip emoji on chat attachment chips with crisp 13px monochrome SVG icons (external-link for web URLs, paperclip for local files).",
            "Added lockstep clickable link chips opening in the default browser on iOS SwiftUI (openURL) and Android Jetpack Compose (LocalUriHandler).",
            "Filtered transient Error: assistant turn placeholders out of outbound chat history so one temporary gateway error never poisons subsequent turns.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.23.7",
        date: "2026-12-11",
        kind: ReleaseKind::Fix,
        title: "Company & Organization Logos in Switcher (Eigna Mark Default)",
        bullets: &[
            "Added a crisp rounded-square company logo slot to the active organization trigger row and every organization row in the Desktop GPUI sidebar switcher, Settings organization pills, and Models company switcher.",
            "Rendered each company's custom logo when configured and defaulted cleanly to the official Eigna mark when no custom logo is set (never a blank box or initials).",
            "Updated iOS SwiftUI (Chats toolbar switcher and Settings organization pills) and Android Jetpack Compose (Chats header switcher, dropdown rows, and Settings organization pills) in lockstep parity.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.23.6",
        date: "2026-12-11",
        kind: ReleaseKind::Fix,
        title: "Auto-Scroll to Latest Message on Conversation Open & Switch",
        bullets: &[
            "Tracked the Desktop GPUI chat thread ScrollHandle so opening the app, switching to any Bot or Group conversation, returning to Chat from another route, or sending a message automatically positions at the latest message.",
            "Followed streaming and incoming replies only while near the bottom so scrolling up to read older conversation history is never fought.",
            "Updated iOS SwiftUI (ScrollViewReader bottom anchor on appear, bot switch, and new messages) and Android Jetpack Compose (LazyListState instant jump on open/switch and animated scroll on new messages) in lockstep parity.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.23.5",
        date: "2026-12-11",
        kind: ReleaseKind::Fix,
        title: "Strict Per-Account Workspace Isolation & Switch Account Flow",
        bullets: &[
            "Scoped Desktop local encrypted state files per normalized account email (state-<sha256>.pqc.json) and wiped in-memory Bots, conversations, groups, routines, models, and sync state on sign-out or account switch while preserving Bots across organization switches for the same person.",
            "Added a Switch account action in the Desktop Account menu and iOS/Android Settings Account cards (with Companies nested under the active Account), appending switch_account=1 to browser handoff URLs so stale browser sessions never loop back into the previous account.",
            "Guarded background Bot sync completions against stale cross-account merges and updated iOS SwiftUI and Android Jetpack Compose in lockstep parity.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.23.4",
        date: "2026-12-11",
        kind: ReleaseKind::Fix,
        title: "Real Microphone Capture, Voice Transcription & Duplex Voice Audio Loop",
        bullets: &[
            "Added native cross-OS in-memory microphone capture (16 kHz mono 16-bit PCM WAV via CoreAudio, WASAPI, and ALSA) wired directly to Mic Dictation and Live Duplex Voice.",
            "Wired Mic Dictation to transcribe recorded audio via /v1/audio/transcriptions into the focused composer, and Duplex Voice to transcribe, dispatch /v1/bots/voice/duplex, and play the Bot's WAV reply with immediate playback error checks.",
            "Added macOS NSMicrophoneUsageDescription and Hardened Runtime com.apple.security.device.audio-input entitlement for notarized builds, plus iOS AVAudioSession speaker and Bluetooth routing parity.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.23.3",
        date: "2026-12-11",
        kind: ReleaseKind::Fix,
        title: "Reload Icon Buttons for Sync Across Desktop, iOS & Android",
        bullets: &[
            "Replaced Sync text buttons across Desktop GPUI (Models header, Settings account banner and workspace actions, External Harnesses, and Devices) with crisp circular 15px refresh-cw SVG icon buttons with hover tooltips and subtle active loading states.",
            "Added lockstep circular reload icon buttons with accessible Sync labels in iOS SwiftUI (arrow.clockwise) and Android Jetpack Compose (Icons.Rounded.Refresh) on the Models and Settings screens.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.23.2",
        date: "2026-12-11",
        kind: ReleaseKind::Fix,
        title: "Crisp Icons Across All Settings Tabs on Desktop, iOS, and Android",
        bullets: &[
            "Added crisp 14px monochrome SVG icons to all 8 Settings tabs on Desktop GPUI (General, Devices, Plugins, Vault, Theming, Voices, Shared VM, and Imports) with active/inactive ink parity across Dark and Light themes.",
            "Embedded clean Lucide-style plug, palette, server, and download vector icons directly in EmbeddedAssets with unit-tested 24x24 currentColor parity.",
            "Added matching SF Symbols section icons in iOS SwiftUI Settings and Material Rounded icons in Android Jetpack Compose Settings cards.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.23.1",
        date: "2026-12-11",
        kind: ReleaseKind::Fix,
        title: "Default-ON Auto-Approve Permissions for External Harnesses & Models Popover Toggle",
        bullets: &[
            "Enabled auto-approve permissions by default across all external harnesses (skip-permissions mode for Claude Code and Antigravity, full-auto mode for Codex and Gemini CLI, and automatic ACP tool permission approval for all firewall-cleared actions).",
            "Added a single-row Auto-approve toggle (Auto / Ask) inside the chat header Models popover right below Reasoning effort showing the active harness flag, persisted per Bot and synced across devices.",
            "Added lockstep Auto-approve Bot configuration toggles and sync state parity in iOS SwiftUI and Android Jetpack Compose.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.23.0",
        date: "2026-12-11",
        kind: ReleaseKind::Feature,
        title: "Rich Clipboard Asset Copy & Paste with Inline Previews + Create-Bot Thread Fix",
        bullets: &[
            "Extended Cmd+V / Ctrl+V across macOS, Windows, and Linux to paste images, videos, audio clips, and documents (raw bitmaps, Finder/Explorer/Linux file copies, and file:// URI lists) with crisp inline composer preview cards showing thumbnails, play/audio/document badges, file sizes, and individual remove controls.",
            "Added 1-click Copy buttons on attached images and generated media cards in chat to place files directly back onto the OS clipboard, plus lockstep Paste from Clipboard support with inline previews on iOS SwiftUI and Android Jetpack Compose.",
            "Fixed a thread desync bug when creating a Bot from the Models screen so the chat header, empty thread, composer placeholder, and right Devices panel all switch atomically to the new Bot and stay pinned across background Bot sync.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.22.2",
        date: "2026-12-11",
        kind: ReleaseKind::Fix,
        title: "Conversation Text Selection, Universal Ctrl+A / Cmd+A Select-All & Mobile Parity",
        bullets: &[
            "Registered global Ctrl+A and Ctrl+C keybindings on macOS, Linux, and Windows (plus Cmd+A and Cmd+C on macOS) so selecting and copying the entire active conversation works reliably without hijacking text input editing.",
            "Sanitized selected and full-conversation clipboard copies to strip internal thinking traces and Sub-Bot spawn directives, highlighted Markdown tables during selection, and cleared selection cleanly on Escape or clicking outside.",
            "Enabled native text selection across all conversation messages on iOS (.textSelection(.enabled)) and Android (SelectionContainer) alongside a 1-tap Copy conversation menu action.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.22.1",
        date: "2026-12-11",
        kind: ReleaseKind::Fix,
        title: "Base Model Family Logos on Every Model Card & Settings Tailscale Card Polish",
        bullets: &[
            "Added brand-family base model logo pills on every model card across Desktop GPUI, iOS SwiftUI, and Android Jetpack Compose (Qwen, Gemma, TimesFM, DeepSeek, Kimi, Ergo, GLM, Muse, Mistral, NVIDIA, Microsoft).",
            "Prevented text and button overflow inside the Connect Mobile (Tailscale) card in Desktop Settings.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.22.0",
        date: "2026-12-11",
        kind: ReleaseKind::Feature,
        title: "Mobile Tailscale Computer Bridge, Dedicated Mobile Onboarding, Unified Per-Person Bots & NCM Badges",
        bullets: &[
            "Added opt-in Remote Mobile Access (Tailscale) in Desktop Settings with detected Tailscale IP:port and copyable 256-bit ACP pairing token, plus native TCP JSON-RPC RemoteComputerClient on iOS and Android to list and chat with your computer's local Bots alongside Cloud Bots.",
            "Fixed Mobile organization switching on iOS and Android by disabling implicit cookie-jar overrides, sending explicit Origin and protocol headers, preserving valid session cookies and memberships, and never wiping personal Bots on org switch.",
            "Added encrypted EGS1 personal Bot sync on iOS and Android so all Bots created on Desktop appear immediately on Mobile and follow the person across every organization.",
            "Replaced Desktop-copied mobile onboarding with a dedicated 3-step Mobile-native flow (Language, Cloud Bots or Tailscale Computer Pairing, Ready) with zero desktop-only CLI harness or local VM steps.",
            "Added a metallic holographic purple NCM badge on NCM architecture model cards across Desktop GPUI, iOS SwiftUI, and Android Jetpack Compose.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.21.2",
        date: "2026-12-10",
        kind: ReleaseKind::Fix,
        title: "Native 4-Provider OAuth Sign-In, Official Brand Marks & Mobile Deep-Link Fix",
        bullets: &[
            "Added native 4-provider OAuth sign-in buttons with official brand marks for Google, Apple, Microsoft, and GitHub across Desktop GPUI, iOS, and Android, launching directly into the chosen provider with email sign-in below an 'or sign in with email' divider.",
            "Added Microsoft as a first-class 1-click sign-in provider alongside Google, Apple, and GitHub across Desktop, iOS, and Android.",
            "Fixed mobile OAuth deep-link handoff by sending return_id mobile so api.eigna.ai and app.eigna.ai redirect directly back to eigna://auth/callback?handoff_id=..., enabling instant in-app sign-in with shared Safari/Passkey/1Password sessions on iOS and Chrome Custom Tabs on Android.",
            "Added iOS .onOpenURL fallback handling for eigna://auth/callback so returning from Safari completes pending PKCE sign-in seamlessly.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.21.1",
        date: "2026-12-10",
        kind: ReleaseKind::Fix,
        title: "QR-Only Channel Pairing, Bot Context Menu & Models GPU/VRAM Cards",
        bullets: &[
            "Redesigned Channels into a compact single-column QR-only pairing flow for WhatsApp, Signal, and Telegram with auto-generated QR codes, collapsible Advanced policy controls, and fixed pill wrapping overflow.",
            "Added a local OpenClaw-style QR pairing bridge on Desktop so local Bots pair WhatsApp and Signal directly on your machine without calling Cloud microVM endpoints.",
            "Added a right-click (Desktop) and long-press (iOS, Android) Bot context menu to Pin or Unpin, Rename, or Delete Bots while protecting Orchestrator Bot, and sanitized legacy <think> tags from sidebar previews.",
            "Enhanced Models screen cards across Desktop, iOS, and Android with GPU name, sanitized Machine ID, live color-coded VRAM usage bar, and precision/quantization badge (FP32, BF16, FP4, Sub-Quant).",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.21.0",
        date: "2026-12-10",
        kind: ReleaseKind::Feature,
        title: "Inline Candle Bars, Interactive Change-Request Canvas & Mobile Parity",
        bullets: &[
            "Added native inline Candlestick Charts inside chat bubbles across Desktop GPUI, iOS SwiftUI, and Android Jetpack Compose, parsing fenced candles/ohlcv/candlestick/json blocks and raw OHLCV JSON objects with emerald bullish and coral bearish bars, Bid/Ask hairlines, 1.0%–5.0% Spread Guard bands, and forecast ranges.",
            "Added the Interactive Change-Request Canvas panel (Desktop right-hand Canvas tab plus native iOS and Android Canvas sheets) with click/tap candle OHLC focus, overlay toggle chips (Spread Guard, Forecast, Bid / Ask), 1-click quick-change suggestions, custom Bot edit instructions, and live automatic revision updates when the Bot replies.",
            "Enabled Open in Canvas on strategy JSON, quoting configs, fenced canvas blocks, and multi-line code or markdown artifacts with line-level focus and copy controls.",
            "Added the v0.21.0 What's New feature spotlight modal with matching hero artwork and synchronized EN, ES, and DE i18n packs across Desktop, iOS, and Android.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.20.1",
        date: "2026-12-09",
        kind: ReleaseKind::Fix,
        title: "Sub-Bots Hierarchy, Shared Parent VM, Auto-Dispatch, Clean Chat & Edel Logo",
        bullets: &[
            "Changed autonomous spawned agents into Sub-Bots owned by their parent Bot (hidden from the top-level sidebar, displayed in the new right-hand Sub-Bots tab with live status, inline transcript Inspect, and Remove controls).",
            "Enforced the strict VM topology across Desktop, iOS, and Android: Groups have no VM, only top-level Bots own 1 VM, and every Sub-Bot inherits and shares its parent Bot's exact VM without counting against VM quotas.",
            "Auto-dispatched every spawned Sub-Bot immediately in parallel with its assigned instructions so Sub-Bots begin working right away instead of sitting idle.",
            "Extracted raw <think> blocks into the collapsible Thinking drawer, stripped control directives from visible chat across Desktop and Mobile, and added strict anti-hallucination prompt rules so Bots wait for real tool and Sub-Bot results.",
            "Replaced the Edel Markets plugin tile with the official Edel brand logo.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.20.0",
        date: "2026-12-09",
        kind: ReleaseKind::Feature,
        title: "Native Figma & Blender Plugins, Language-First Onboarding, Calm Sidebar & i18n (EN · ES · DE)",
        bullets: &[
            "Added the native Figma plugin (Personal Access Tokens, op:// references, Figma Desktop MCP, Figma Remote MCP) and native Blender 3D Studio plugin (127.0.0.1:9876 socket and Streamable HTTP MCP), with posting comments and bpy scripts strictly gated in Needs you.",
            "Added a 5-step Language-First Onboarding walkthrough across Desktop, iOS, and Android with live language switching, Needs you control preview, 1-click external harness detection and setup (Claude Code, Codex, AGY, Cursor, Gemini CLI, Ollama / LM Studio), quick-jump plugin pills, and Settings replay.",
            "Collapsed the Desktop Bots sidebar by default on fresh installs for a calm workspace, adding a top-left Show Bots toggle button with Cmd/Ctrl+B shortcut and persisted open/closed preference.",
            "Added 1-JSON-per-language i18n packs (en.json, es.json, de.json) with an instant English, Español, and Deutsch language switcher in Settings across Desktop GPUI, iOS SwiftUI, and Android Kotlin.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.19.0",
        date: "2026-12-09",
        kind: ReleaseKind::Feature,
        title: "Instant Cloud microVM Clicks, Right-Click Support & Native QR Channel Pairing",
        bullets: &[
            "Clicking, right-clicking, or scrolling any awake Cloud microVM viewport now auto-enables direct control immediately with emerald click-ring feedback, sending micro-pill status, and monotonic frame sequencing so background polls never overwrite fresh clicks.",
            "Added 1-click Rebuild & upgrade VM so existing Bots can upgrade to faster Cloud microVMs effortlessly, and auto-enabled control when entering Fullscreen.",
            "Added native QR Channel Pairing for WhatsApp and Signal linked devices plus Telegram Bot pairing across Desktop, iOS, and Android, with DM Policy controls (Pairing, Allowlist, Disabled), 6-character sender request Approve/Dismiss queues, allowlist management, and mandatory Needs you outbound approval.",
            "Replaced legacy browser toolbar shortcuts with the native Channels QR pairing drawer across Desktop, iOS, and Android.",
            "Unified Edel Markets (Finance & Trading) into the standard Plugins catalog across Desktop, iOS, and Android, using MainNet https://mcp.edel-api.xyz/mcp.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.18.1",
        date: "2026-12-09",
        kind: ReleaseKind::Fix,
        title: "Native Ubuntu .deb Packages, Eigna Local Node Auto-Detection & Windows Signing Readiness",
        bullets: &[
            "Added first-class Eigna Local Node (http://127.0.0.1:8400/v1, with EIGNA_LOCAL_NODE_URL override) auto-detection so local models auto-attach on startup and work in one click with any Bot.",
            "Added native Ubuntu .deb desktop packages for linux-amd64 and linux-arm64 with eigna:// and eigna-bots:// desktop handlers and zero libfuse2 dependency.",
            "Added conditional Azure Artifact Signing support to the Windows desktop release pipeline and lockstep v0.18.1 mobile builds across iOS and Android.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.18.0",
        date: "2026-12-09",
        kind: ReleaseKind::Feature,
        title: "Google Workspace Multi-Account Plugins, 24/7 Cloud Routines, Messaging Suite & Native Mobile",
        bullets: &[
            "Added multi-account Gmail support with independent encrypted Vault credentials plus 1-click Google Calendar, Google Drive, Google Sheets, and unified Google Workspace bundle plugins.",
            "Added 24/7 Cloud Routine sync with per-routine run-when-offline toggle, cloud badges, and overnight run history inside every Bot and Group Routines tab.",
            "Added WhatsApp Business (plus native QR linked-device pairing), Telegram, Signal, Zernio, X, and Higgsfield plugins with mandatory Needs you human approval on every outbound send, publish, or video generation action.",
            "Added on-demand 1Password op://vault/item/field secret resolution with strict output redaction, metadata-only 1Password plugin tools, and 1-click Custom Streamable HTTP MCP quick-presets.",
            "Added zero-card Pro Trial countdown pill, self-serve Manage billing Stripe Customer Portal button, and iOS and Android native mobile app download cards in Settings.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.17.1",
        date: "2026-12-08",
        kind: ReleaseKind::Fix,
        title: "Windows Native GUI Subsystem & Fullscreen Interactive VM Screen",
        bullets: &[
            "Configured the Windows desktop release binary with the native GUI subsystem and hidden background subprocess windows so launching Eigna Bots never opens or flashes a stray terminal window.",
            "Added prominent Fullscreen buttons across the Cloud VM Screen toolbar, floating viewport corner, and bottom bar beside Take over, upgrading the expanded VM workspace to 96% x 94% with letterbox-aware click accuracy.",
            "Added a fullscreen expand and exit toggle with aspect-fit touch mapping to the Mobile Eigna Cloud Screen sheet.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.17.0",
        date: "2026-12-08",
        kind: ReleaseKind::Feature,
        title: "Per-Bot & Group Routines + 1-Click Browser OAuth Plugins",
        bullets: &[
            "Moved Routines directly inside each Bot and each Group panel (Routines tab) with natural-language scheduling, 1-click cadence presets, Run now, Pause/Resume, and encrypted cross-device sync.",
            "Added 1-click browser OAuth connect for Gmail, GitHub, Slack, Linear, and Stripe via the Eigna OAuth broker with automatic token refresh and collapsed Advanced manual connect.",
            "Added Edel Markets (Finance & Trading) plugin support and tail-first large transcript importing in Settings -> Imports.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.16.1",
        date: "2026-12-08",
        kind: ReleaseKind::Fix,
        title: "Polish Patch: Edit Modal Focus, Compact Bot Panel, Tables & Harness Spawning",
        bullets: &[
            "Fixed Edit Bot modal input focus so clicking Name, Role, or Prompt yours never gets stolen by the chat thread underneath.",
            "Added Hide from sidebar and Show Orchestrator Bot controls in the Bot panel, Edit Bot modal, sidebar + menu, and Settings -> General while keeping Orchestrator Bot non-deletable.",
            "Fixed Orchestrator Bot creation prompts in English and Spanish so Bots backed by connected external harnesses (Claude Code, Codex, AGY, Cursor, OpenCode) resolve behind the Privacy Firewall.",
            "Fixed Look carousel navigation arrows and viewport clipping across all 11 looks in New Bot and Edit Bot.",
            "Added the Eigna Labs mark to every Eigna model card in New Bot Routing, Models, and the chat composer picker.",
            "Added native Markdown table rendering in assistant replies, tightened user image bubble width and bottom padding on maximized screens, and compacted the right-hand Bot panel with Eigna Cloud badges.",
            "Added 3-state Loading to Stop voice preview controls with instant local WAV preview caching, unified Edel Markets (Finance & Trading), and switched Settings -> Imports to tail-read large JSONL transcripts.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.16.0",
        date: "2026-12-08",
        kind: ReleaseKind::Feature,
        title: "Duplex Bot Voice, Skills, Models Create Bot & Open Zed",
        bullets: &[
            "Added full-duplex Bot Voice mode with built-in Aria and Atlas voices, owner voice cloning in Settings -> Voices, per-Bot persistent voice selection, and message Read Aloud.",
            "Added per-Bot skills/ and commands/ workspace folders with host and harness discovery and a compact / slash-command autocomplete palette in chat.",
            "Replaced Use with Create Bot on every Models card to launch a pre-bound specialist Bot in one click.",
            "Added an Open Zed action to both the side panel and expanded Cloud VM Screen toolbars.",
            "Added the Minor/Major What's New feature spotlight modal and full Release Changelog viewer.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.15.0",
        date: "2026-12-08",
        kind: ReleaseKind::Feature,
        title: "Bot Studio UX, Expanded VM Modal, PQ Vault & Brand Theming",
        bullets: &[
            "Decluttered New Bot with a horizontal Look carousel and Prompt yours custom AI avatars.",
            "Added Edit Bot and Delete Bot modal with full cross-device sync.",
            "Added the expanded centered Cloud VM workspace modal and Clear VM files action.",
            "Added the per-user encrypted PQ Vault tab and live Organization Brand Theming in Settings -> Theming.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.14.0",
        date: "2026-12-08",
        kind: ReleaseKind::Feature,
        title: "Real Plugins, Gmail OAuth2 PKCE & 24/7 Routines",
        bullets: &[
            "Added real Plugin connections with native Gmail OAuth2 PKCE and custom MCP server discovery.",
            "Wired Bot tool-calling loops across enabled plugins and 24/7 Routine schedules.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.13.2",
        date: "2026-12-08",
        kind: ReleaseKind::Fix,
        title: "Mandatory Sign-In Gate & Callback Polish",
        bullets: &[
            "Enforced the mandatory Sign-In gate whenever a session credential is missing or expired.",
            "Polished the pure black Eigna sign-in callback page and fixed Settings security card overflow.",
        ],
    },
    ReleaseChangelogEntry {
        version: "0.13.1",
        date: "2026-12-08",
        kind: ReleaseKind::Fix,
        title: "Session Auth, Model Reconciliation & VM Cleanup",
        bullets: &[
            "Prioritized live session authentication and cross-org model reconciliation on sync.",
            "Protected the Orchestrator Bot as immutable and ensured complete local and Cloud VM cleanup on Bot delete.",
        ],
    },
];

/// Parses a `MAJOR.MINOR.PATCH` SemVer string (with optional leading `v` or prerelease tag).
pub fn parse_semver(version: &str) -> Option<(u32, u32, u32)> {
    let trimmed = version.trim().trim_start_matches('v');
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next()?.parse::<u32>().ok()?;
    let patch = parts.next()?.parse::<u32>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Normalizes a version string to canonical `MAJOR.MINOR.PATCH` form without a leading `v`.
pub fn normalize_version_str(version: &str) -> String {
    version.trim().trim_start_matches('v').to_string()
}

/// Returns `true` ONLY for Minor (`x.Y.0`) and Major (`X.0.0`) feature releases (`patch == 0`).
/// Patch releases and hotfixes (`x.y.Z` where `Z > 0`) strictly return `false`.
pub fn is_feature_release(version: &str) -> bool {
    matches!(parse_semver(version), Some((_, _, 0)))
}

/// Pure gate deciding whether to display the compact "What's New" Feature Spotlight modal.
///
/// Never triggers when logged out (behind the mandatory login gate), never triggers for patch
/// hotfixes, never triggers without a matching spotlight entry, and never repeats once seen.
pub fn should_show_feature_modal(
    current_version: &str,
    last_seen: Option<&str>,
    is_logged_in: bool,
    has_spotlight: bool,
) -> bool {
    if !is_logged_in || !has_spotlight || !is_feature_release(current_version) {
        return false;
    }
    let current_norm = normalize_version_str(current_version);
    !matches!(last_seen.map(normalize_version_str), Some(seen) if seen == current_norm)
}

/// Returns the curated feature spotlight for `version` if `version` is a Minor/Major release.
pub fn active_spotlight_for(version: &str) -> Option<&'static FeatureSpotlight> {
    if !is_feature_release(version) {
        return None;
    }
    let norm = normalize_version_str(version);
    FEATURE_SPOTLIGHTS.iter().find(|s| s.version == norm)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::EmbeddedAssets;
    use gpui::AssetSource;

    #[test]
    fn is_feature_release_allows_minor_and_major_and_blocks_all_patch_hotfixes() {
        assert!(is_feature_release("0.16.0"));
        assert!(is_feature_release("v0.16.0"));
        assert!(is_feature_release("1.0.0"));
        assert!(is_feature_release("2.4.0"));

        assert!(!is_feature_release("0.16.1"));
        assert!(!is_feature_release("v0.16.2"));
        assert!(!is_feature_release("0.13.2"));
        assert!(!is_feature_release("0.13.1"));
        assert!(!is_feature_release("1.0.1"));
        assert!(!is_feature_release("invalid"));
    }

    #[test]
    fn should_show_feature_modal_enforces_login_semver_spotlight_and_seen_version_gates() {
        // Minor unseen while signed in with spotlight -> TRUE
        assert!(should_show_feature_modal("0.18.0", None, true, true));
        assert!(should_show_feature_modal(
            "0.18.0",
            Some("0.17.1"),
            true,
            true
        ));
        assert!(should_show_feature_modal("0.17.0", None, true, true));
        assert!(should_show_feature_modal(
            "0.17.0",
            Some("0.16.1"),
            true,
            true
        ));
        assert!(should_show_feature_modal("0.16.0", None, true, true));
        assert!(should_show_feature_modal(
            "0.16.0",
            Some("0.15.0"),
            true,
            true
        ));
        assert!(should_show_feature_modal(
            "1.0.0",
            Some("0.18.0"),
            true,
            true
        ));

        // Logged out (mandatory login gate) -> FALSE
        assert!(!should_show_feature_modal("0.18.0", None, false, true));
        assert!(!should_show_feature_modal("0.17.0", None, false, true));

        // Patch release -> FALSE even when signed in and unseen
        assert!(!is_feature_release("0.18.1"));
        assert!(!should_show_feature_modal("0.18.1", None, true, true));
        assert!(!is_feature_release("0.17.1"));
        assert!(!should_show_feature_modal("0.17.1", None, true, true));
        assert!(!should_show_feature_modal(
            "0.17.1",
            Some("0.17.0"),
            true,
            true
        ));
        assert!(active_spotlight_for("0.17.1").is_none());
        assert!(!should_show_feature_modal("0.16.1", None, true, true));
        assert!(!should_show_feature_modal(
            "0.16.1",
            Some("0.16.0"),
            true,
            true
        ));
        assert!(!should_show_feature_modal("0.13.2", None, true, true));
        assert!(!should_show_feature_modal("0.20.1", None, true, true));
        assert!(!should_show_feature_modal(
            "0.20.1",
            Some("0.20.0"),
            true,
            true
        ));
        assert!(active_spotlight_for("0.20.1").is_none());
        assert_eq!(FEATURE_SPOTLIGHTS[0].version, "0.24.0");
        assert_eq!(RELEASE_CHANGELOG[0].version, "0.24.1");
        assert_eq!(RELEASE_CHANGELOG[0].kind, ReleaseKind::Fix);
        assert_eq!(RELEASE_CHANGELOG[1].version, "0.24.0");
        assert_eq!(RELEASE_CHANGELOG[1].kind, ReleaseKind::Feature);
        assert_eq!(RELEASE_CHANGELOG[2].version, "0.23.9");
        assert_eq!(RELEASE_CHANGELOG[2].kind, ReleaseKind::Fix);
        assert_eq!(RELEASE_CHANGELOG[3].version, "0.23.8");
        assert_eq!(RELEASE_CHANGELOG[3].kind, ReleaseKind::Fix);
        assert_eq!(RELEASE_CHANGELOG[4].version, "0.23.7");
        assert_eq!(RELEASE_CHANGELOG[4].kind, ReleaseKind::Fix);
        assert_eq!(RELEASE_CHANGELOG[5].version, "0.23.6");
        assert_eq!(RELEASE_CHANGELOG[5].kind, ReleaseKind::Fix);
        assert_eq!(RELEASE_CHANGELOG[6].version, "0.23.5");
        assert_eq!(RELEASE_CHANGELOG[6].kind, ReleaseKind::Fix);
        assert_eq!(RELEASE_CHANGELOG[7].version, "0.23.4");
        assert_eq!(RELEASE_CHANGELOG[7].kind, ReleaseKind::Fix);
        assert_eq!(RELEASE_CHANGELOG[8].version, "0.23.3");
        assert_eq!(RELEASE_CHANGELOG[8].kind, ReleaseKind::Fix);
        assert_eq!(RELEASE_CHANGELOG[9].version, "0.23.2");
        assert_eq!(RELEASE_CHANGELOG[9].kind, ReleaseKind::Fix);
        assert_eq!(RELEASE_CHANGELOG[10].version, "0.23.1");
        assert_eq!(RELEASE_CHANGELOG[10].kind, ReleaseKind::Fix);
        assert_eq!(RELEASE_CHANGELOG[11].version, "0.23.0");
        assert_eq!(RELEASE_CHANGELOG[11].kind, ReleaseKind::Feature);
        assert_eq!(FEATURE_SPOTLIGHTS[0].version, "0.24.0");
        assert!(active_spotlight_for("0.24.1").is_none());
        assert!(!should_show_feature_modal(
            "0.24.1",
            Some("0.24.0"),
            true,
            true
        ));
        assert!(active_spotlight_for("0.24.0").is_some());
        assert!(active_spotlight_for("0.23.9").is_none());
        assert!(active_spotlight_for("0.23.8").is_none());
        assert!(active_spotlight_for("0.23.7").is_none());
        assert!(active_spotlight_for("0.23.6").is_none());
        assert!(active_spotlight_for("0.23.5").is_none());
        assert!(active_spotlight_for("0.23.3").is_none());
        assert!(active_spotlight_for("0.23.4").is_none());
        assert!(active_spotlight_for("0.23.2").is_none());
        assert!(active_spotlight_for("0.23.1").is_none());
        assert!(active_spotlight_for("0.23.0").is_some());
        assert!(active_spotlight_for("0.22.2").is_none());
        assert!(active_spotlight_for("0.22.1").is_none());
        assert!(active_spotlight_for("0.22.0").is_some());
        assert!(active_spotlight_for("0.21.2").is_none());
        assert!(active_spotlight_for("0.21.1").is_none());
        assert!(active_spotlight_for("0.19.1").is_none());
        assert!(active_spotlight_for("0.18.1").is_none());

        // Already seen -> FALSE
        assert!(!should_show_feature_modal(
            "0.21.0",
            Some("0.21.0"),
            true,
            true
        ));
        assert!(!should_show_feature_modal(
            "0.21.0",
            Some("v0.21.0"),
            true,
            true
        ));

        // Missing spotlight definition -> FALSE
        assert!(!should_show_feature_modal("0.22.0", None, true, false));
    }

    #[test]
    fn active_spotlight_v0_21_0_hero_asset_is_embedded_and_copy_is_compliant() {
        let spotlight = active_spotlight_for("0.21.0").expect("v0.21.0 spotlight must exist");
        assert_eq!(
            spotlight.headline,
            "Inline Candle Bars & Interactive Change-Request Canvas"
        );
        assert_eq!(spotlight.highlights.len(), 4);
        assert!(active_spotlight_for("0.20.0").is_some());
        assert!(active_spotlight_for("0.19.0").is_some());
        assert!(active_spotlight_for("0.18.0").is_some());
        assert!(active_spotlight_for("0.17.0").is_some());
        assert!(active_spotlight_for("0.16.0").is_some());
        assert!(active_spotlight_for("0.21.1").is_none());
        assert!(active_spotlight_for("0.20.1").is_none());
        assert!(active_spotlight_for("0.19.1").is_none());
        assert!(active_spotlight_for("0.18.1").is_none());
        assert!(active_spotlight_for("0.17.1").is_none());

        let assets = EmbeddedAssets;
        for sp in FEATURE_SPOTLIGHTS {
            let hero_bytes = assets
                .load(sp.hero_asset_path)
                .expect("asset source error")
                .expect("spotlight hero image must be embedded");
            assert!(
                hero_bytes.starts_with(b"\x89PNG") || hero_bytes.starts_with(b"\xff\xd8\xff"),
                "spotlight hero must be valid PNG or JPEG: {}",
                sp.hero_asset_path
            );
            assert!(
                crate::theme::embedded_media_image(sp.hero_asset_path).is_some(),
                "spotlight hero image must decode into RenderImage: {}",
                sp.hero_asset_path
            );

            for h in sp.highlights {
                assert!(
                    assets.load(h.icon_path).unwrap().is_some(),
                    "missing highlight icon {}",
                    h.icon_path
                );
            }
        }

        // Copy compliance: zero forbidden product terms, zero double dashes, zero WhatsApp Web shortcuts.
        let mut all_copy: Vec<&str> = vec![
            spotlight.eyebrow,
            spotlight.headline,
            spotlight.summary,
            spotlight.primary_cta_label,
        ];
        for h in spotlight.highlights {
            all_copy.push(h.title);
            all_copy.push(h.detail);
        }
        for entry in RELEASE_CHANGELOG {
            all_copy.push(entry.title);
            all_copy.extend(entry.bullets.iter().copied());
        }
        for line in all_copy {
            let lc = line.to_ascii_lowercase();
            assert!(!lc.contains("beta"), "forbidden 'beta' in: {line}");
            assert!(!lc.contains("coworker"), "forbidden 'coworker' in: {line}");
            assert!(
                !lc.contains("connector"),
                "forbidden 'connector' in: {line}"
            );
            assert!(
                !lc.contains("integration"),
                "forbidden 'integration' in: {line}"
            );
            assert!(
                !lc.contains("whatsapp web"),
                "forbidden 'whatsapp web' in: {line}"
            );
            assert!(
                !lc.contains("edel markets mcp"),
                "forbidden 'edel markets mcp' in: {line}"
            );
            assert!(!lc.contains("testnet"), "forbidden 'testnet' in: {line}");
            assert!(!line.contains("--"), "forbidden '--' in: {line}");
        }
    }
}
