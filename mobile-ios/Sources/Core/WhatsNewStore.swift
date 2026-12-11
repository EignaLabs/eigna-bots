import Foundation

public enum ReleaseKind: String, Codable, Sendable {
    case feature
    case fix
}

public struct SemVer: Equatable, Comparable, Sendable {
    public let major: Int
    public let minor: Int
    public let patch: Int

    public init(major: Int, minor: Int, patch: Int) {
        self.major = major
        self.minor = minor
        self.patch = patch
    }

    public static func < (lhs: SemVer, rhs: SemVer) -> Bool {
        if lhs.major != rhs.major { return lhs.major < rhs.major }
        if lhs.minor != rhs.minor { return lhs.minor < rhs.minor }
        return lhs.patch < rhs.patch
    }
}

public struct FeatureHighlight: Identifiable, Equatable, Sendable {
    public let id: String
    public let icon: String
    public let title: String
    public let detail: String

    public init(id: String, icon: String, title: String, detail: String) {
        self.id = id
        self.icon = icon
        self.title = title
        self.detail = detail
    }
}

public struct FeatureSpotlight: Identifiable, Equatable, Sendable {
    public var id: String { version }
    public let version: String
    public let eyebrow: String
    public let headline: String
    public let summary: String
    public let heroAssetName: String
    public let primaryCtaLabel: String
    public let highlights: [FeatureHighlight]
}

public struct ReleaseChangelogEntry: Identifiable, Equatable, Sendable {
    public var id: String { version }
    public let version: String
    public let date: String
    public let kind: ReleaseKind
    public let title: String
    public let bullets: [String]
}

/// Strict SemVer "What's New" Feature Spotlight gate.
/// Minor (`x.Y.0`) and Major (`X.0.0`) releases display a compact modal once after login.
/// Patch hotfixes (`x.y.Z` where `Z > 0`) never show a modal and live strictly in the Changelog.
public enum WhatsNewStore {
    public static let currentAppVersion: String = "0.24.0"
    public static let lastSeenStorageKey: String = "eigna.last_seen_feature_modal_version"

    public static let featureSpotlights: [FeatureSpotlight] = [
        FeatureSpotlight(
            version: "0.24.0",
            eyebrow: "v0.24.0 · What's new",
            headline: "Secretary Bot: Second Brain, Contact Map & Call Notes",
            summary: "Unify your cross-harness memory, scan full Telegram history locally after standard pairing, cross-map LinkedIn career moves on an interactive Relationship Map, and capture Granola-style structured call notes.",
            heroAssetName: "WhatsNewV0240Hero",
            primaryCtaLabel: "Got it",
            highlights: [
                FeatureHighlight(
                    id: "joined-cross-harness-memory",
                    icon: "brain.head.profile",
                    title: "Joined Cross-Harness Memory & Secretary Bot",
                    detail: "Auto-import local Claude Code, Codex, AGY, Cursor, and ChatGPT history into a per-account encrypted Second Brain with an Own Model vs Massive Context benchmark proof."
                ),
                FeatureHighlight(
                    id: "gated-telegram-history-scan",
                    icon: "paperplane.fill",
                    title: "Gated Telegram Full-History Scanner",
                    detail: "Pair Telegram with our standard pairing flow to unlock local sealed full-history scanning with live progress and automatic commitment extraction."
                ),
                FeatureHighlight(
                    id: "linkedin-contact-map",
                    icon: "person.3.sequence.fill",
                    title: "LinkedIn Contact Map & Second-Brain Tasks",
                    detail: "Cross-map LinkedIn Connections.csv onto your Telegram contacts to flag career moves and check off follow-ups in the Brain tab."
                ),
                FeatureHighlight(
                    id: "granola-call-notes",
                    icon: "mic.fill",
                    title: "Granola-Style Call Listener & Notetaker",
                    detail: "Record calls and summarize Key Points, Decisions, Commitments, and Follow-Up Tasks automatically via eigna-base."
                ),
            ]
        ),
        FeatureSpotlight(
            version: "0.23.0",
            eyebrow: "v0.23.0 · What's new",
            headline: "Rich Clipboard Asset Paste & Full Conversation Selection",
            summary: "Paste images, videos, audio clips, and documents straight from the clipboard with crisp inline previews, select across every message, and copy full conversations in one tap.",
            heroAssetName: "WhatsNewV0230Hero",
            primaryCtaLabel: "Got it",
            highlights: [
                FeatureHighlight(
                    id: "clipboard-asset-paste",
                    icon: "doc.on.clipboard.fill",
                    title: "Rich Clipboard Asset Paste",
                    detail: "Tap Paste in the chat composer to attach images, videos, audio clips, PDFs, and documents from the iOS clipboard with inline thumbnails, badges, and sizes."
                ),
                FeatureHighlight(
                    id: "inline-media-previews",
                    icon: "photo.on.rectangle.angled",
                    title: "Crisp Inline Composer Previews",
                    detail: "Inspect image thumbnails, video play badges, audio waveform chips, and document type badges with 1-tap removal before sending."
                ),
                FeatureHighlight(
                    id: "full-conversation-copy",
                    icon: "doc.on.doc",
                    title: "Full Conversation Selection & Copy",
                    detail: "Select text across any message bubble or copy the full sanitized conversation straight from the chat menu."
                ),
                FeatureHighlight(
                    id: "instant-bot-creation-sync",
                    icon: "sparkles",
                    title: "Instant Bot Creation Switching",
                    detail: "New Bots created from Models stay synced and aligned across Desktop, iOS, and Android."
                ),
            ]
        ),
        FeatureSpotlight(
            version: "0.22.0",
            eyebrow: "v0.22.0 · What's new",
            headline: "Tailscale Computer Bridge, Unified Bots & NCM Badges",
            summary: "Pair your Mac or Windows computer over Tailscale to control local Bots right from iOS, keep all your personal Bots synced across organizations, onboard in 3 mobile-native steps, and spot NCM models with a metallic purple badge.",
            heroAssetName: "WhatsNewV0220Hero",
            primaryCtaLabel: "Got it",
            highlights: [
                FeatureHighlight(
                    id: "tailscale-computer-bridge",
                    icon: "desktopcomputer",
                    title: "Tailscale Computer Bridge",
                    detail: "Connect directly to your Mac or Windows running Eigna Bots over Tailscale and chat with local Bots alongside Eigna Cloud Bots."
                ),
                FeatureHighlight(
                    id: "unified-per-person-bots",
                    icon: "person.2.wave.2.fill",
                    title: "Unified Per-Person Bots",
                    detail: "All of your Bots sync from Desktop to Mobile and stay intact whenever you switch organizations."
                ),
                FeatureHighlight(
                    id: "mobile-native-onboarding",
                    icon: "iphone",
                    title: "Dedicated 3-Step Mobile Onboarding",
                    detail: "Choose your language, pick Eigna Cloud Bots or pair your computer over Tailscale, and open your Bots immediately."
                ),
                FeatureHighlight(
                    id: "ncm-metallic-badge",
                    icon: "sparkles",
                    title: "Metallic Purple NCM Model Badge",
                    detail: "NCM architecture models now feature a signature holographic metallic purple badge on the Models screen."
                ),
            ]
        ),
        FeatureSpotlight(
            version: "0.21.0",
            eyebrow: "v0.21.0 · What's new",
            headline: "Inline Candle Bars & Interactive Change-Request Canvas",
            summary: "Render crisp candlestick charts right inside chat with Bid/Ask, Spread Guard, and forecast overlays, then open any chart, strategy JSON, or document in Canvas to request targeted Bot changes.",
            heroAssetName: "WhatsNewV0210Hero",
            primaryCtaLabel: "Got it",
            highlights: [
                FeatureHighlight(
                    id: "inline-candle-charts",
                    icon: "chart.bar.xaxis",
                    title: "Inline Candlestick Charts in Chat",
                    detail: "View OHLC candle bars with Bid/Ask hairlines, 1.0%–5.0% Spread Guard bands, and forecast ranges right inside Bot replies."
                ),
                FeatureHighlight(
                    id: "interactive-canvas-revisions",
                    icon: "arrow.up.left.and.arrow.down.right",
                    title: "Interactive Canvas & Live Revisions",
                    detail: "Tap Open in Canvas on any chart, quoting config, or code block to inspect bars or lines and watch revisions refresh automatically."
                ),
                FeatureHighlight(
                    id: "targeted-change-requests",
                    icon: "pencil.and.outline",
                    title: "Targeted Change Requests",
                    detail: "Tap any candle bar or line, toggle overlays, and send 1-click or custom change instructions straight to your active Bot."
                ),
                FeatureHighlight(
                    id: "lockstep-mobile-parity",
                    icon: "iphone",
                    title: "Lockstep Native iOS & Android Parity",
                    detail: "Native SwiftUI Canvas charts on iOS and Jetpack Compose Canvas charts on Android with identical change-request sheets and EN/ES/DE packs."
                ),
            ]
        ),
        FeatureSpotlight(
            version: "0.20.0",
            eyebrow: "v0.20.0 · What's new",
            headline: "Creative Plugins, Language-First Onboarding & Calm Workspace",
            summary: "Connect native Figma and Blender plugins with Needs you approval, onboard in English, Spanish, or German with 1-click harness setup, and start in a calm workspace.",
            heroAssetName: "WhatsNewV0200Hero",
            primaryCtaLabel: "Got it",
            highlights: [
                FeatureHighlight(
                    id: "native-figma-blender-plugins",
                    icon: "paintbrush.pointed.fill",
                    title: "Native Figma & Blender Plugins",
                    detail: "Inspect Figma files, design tokens, and live Blender 3D scenes while keeping comments and bpy scripts gated in Needs you."
                ),
                FeatureHighlight(
                    id: "language-first-onboarding-harnesses",
                    icon: "sparkles",
                    title: "Language-First Onboarding & Harness Setup",
                    detail: "Start in your language and connect Claude Code, Codex, AGY, Cursor, Gemini CLI, or Ollama / LM Studio in one click."
                ),
                FeatureHighlight(
                    id: "calm-default-workspace",
                    icon: "sidebar.left",
                    title: "Calm Default Workspace",
                    detail: "The Bots sidebar starts hidden on first visit on Desktop to reduce visual noise and opens anytime from the top-left button or Cmd/Ctrl+B."
                ),
                FeatureHighlight(
                    id: "multi-language-i18n",
                    icon: "globe",
                    title: "Multi-Language i18n (EN · ES · DE)",
                    detail: "Switch instantly between English, Español, and Deutsch in Settings using clean 1-JSON-per-language packs across Desktop, iOS, and Android."
                ),
            ]
        ),
        FeatureSpotlight(
            version: "0.19.0",
            eyebrow: "v0.19.0 · What's new",
            headline: "Instant Cloud microVM Clicks & Native QR Channel Pairing",
            summary: "Tap any awake Cloud microVM to click immediately with crisp ring feedback, and link WhatsApp, Signal, and Telegram natively with CoreImage QR codes and sender approval queues.",
            heroAssetName: "WhatsNewV0190Hero",
            primaryCtaLabel: "Continue",
            highlights: [
                FeatureHighlight(
                    id: "instant-vm-taps",
                    icon: "hand.tap.fill",
                    title: "Instant Cloud microVM Taps",
                    detail: "Tapping any awake Cloud VM screen auto-enables control immediately with exact aspect-fit coordinates and tactile emerald ring feedback."
                ),
                FeatureHighlight(
                    id: "native-qr-channels",
                    icon: "qrcode",
                    title: "Native QR Channel Pairing",
                    detail: "Link WhatsApp and Signal devices by scanning a razor-sharp CoreImage QR code directly inside Eigna Bots, plus Telegram Bot pairing."
                ),
                FeatureHighlight(
                    id: "pairing-security",
                    icon: "lock.shield.fill",
                    title: "DM Policy & Sender Approval Queue",
                    detail: "Switch between Pairing, Allowlist, and Disabled modes, approve or dismiss 6-character sender codes in 1 tap, and enforce Needs You on outbound sends."
                ),
            ]
        ),
        FeatureSpotlight(
            version: "0.18.0",
            eyebrow: "v0.18.0 · What's new",
            headline: "Pure Native Mobile, Multi-Account Workspace & 24/7 Cloud Routines",
            summary: "Eigna Bots for iOS is now 100% native SwiftUI with multi-account Google Workspace plugins, 24/7 server-side Routines, and zero-card Cloud trial controls.",
            heroAssetName: "WhatsNewV0180Hero",
            primaryCtaLabel: "Continue",
            highlights: [
                FeatureHighlight(
                    id: "native-swiftui",
                    icon: "iphone",
                    title: "Pure Native SwiftUI Experience",
                    detail: "Instant startup, native Keychain storage, smooth 120Hz scrolling, and fullscreen interactive Cloud VM touch control."
                ),
                FeatureHighlight(
                    id: "multi-account-workspace",
                    icon: "envelope.badge.shield.half.filled",
                    title: "Multi-Account Workspace & Messaging Plugins",
                    detail: "Connect multiple Gmail accounts, Calendar, Drive, Sheets, WhatsApp, Telegram, Signal, and 1Password op:// references in one click."
                ),
                FeatureHighlight(
                    id: "cloud-routines-247",
                    icon: "clock.badge.checkmark",
                    title: "24/7 Cloud Bot Routines",
                    detail: "Keep scheduled Bot and Group routines running on Eigna Cloud even while your devices are offline, with instant catch-up run logs."
                ),
            ]
        ),
        FeatureSpotlight(
            version: "0.17.0",
            eyebrow: "v0.17.0 · What's new",
            headline: "Bot & Group Routines + 1-Click Browser Plugins",
            summary: "Schedule 24/7 autonomous routines directly inside every Bot or Group and connect Gmail, GitHub, Slack, Linear, and Stripe in one click.",
            heroAssetName: "WhatsNewV0180Hero",
            primaryCtaLabel: "Got it",
            highlights: [
                FeatureHighlight(
                    id: "bot-group-routines",
                    icon: "calendar.badge.clock",
                    title: "Per-Bot & Group Routines",
                    detail: "Schedule autonomous routines inside each Bot or Group panel, synced across Desktop and Mobile."
                ),
                FeatureHighlight(
                    id: "one-click-oauth-plugins",
                    icon: "link.badge.plus",
                    title: "1-Click Browser OAuth Plugins",
                    detail: "Connect Gmail, GitHub, Slack, Linear, and Stripe directly in your browser without manual tokens."
                ),
            ]
        ),
        FeatureSpotlight(
            version: "0.16.0",
            eyebrow: "v0.16.0 · What's new",
            headline: "Duplex Bot Voice, Skills & Zed in Cloud VMs",
            summary: "Every Bot can speak in its own persistent voice, run slash commands, and open Zed live on Screen.",
            heroAssetName: "WhatsNewV0180Hero",
            primaryCtaLabel: "Got it",
            highlights: [
                FeatureHighlight(
                    id: "duplex-voice",
                    icon: "waveform",
                    title: "Duplex Bot Voice & Voice Cloning",
                    detail: "Speak live with Aria, Atlas, or clone your own voice per Bot."
                ),
                FeatureHighlight(
                    id: "cloud-vm-zed",
                    icon: "macwindow",
                    title: "Open Zed inside Cloud VMs",
                    detail: "Launch open-source Zed right from the Cloud VM Screen toolbar."
                ),
            ]
        ),
    ]

    public static let releaseChangelog: [ReleaseChangelogEntry] = [
        ReleaseChangelogEntry(
            version: "0.24.0",
            date: "2026-12-11",
            kind: .feature,
            title: "Secretary Bot (Founder & CEO): Joined Cross-Harness Memory, Contact Map & Call Notes",
            bullets: [
                "Added per-account Joined Cross-Harness Memory with Own Model vs Massive Context benchmark proof and Founder / CEO Secretary Bot template.",
                "Added mandatory Telegram pairing gate unlocking local full-history scanning with live progress and commitment extraction.",
                "Added LinkedIn Connections.csv cross-mapping with career-change flags, visual Relationship Map, and checkable Second-Brain Follow-Ups & Call Notes in the Brain tab.",
            ]
        ),
        ReleaseChangelogEntry(
            version: "0.23.0",
            date: "2026-12-11",
            kind: .feature,
            title: "Rich Clipboard Asset Paste with Inline Previews & Create-Bot Thread Sync",
            bullets: [
                "Added 1-tap Paste from Clipboard in the iOS chat composer reading images, videos, audio clips, PDFs, and file URLs from UIPasteboard with crisp inline thumbnails, play/audio/document badges, file sizes, and remove controls.",
                "Upgraded image attachments in the composer to display real inline UIImage thumbnails alongside video, audio, and document preview chips.",
                "Synced with Desktop v0.23.0 cross-OS clipboard copy/paste and atomic Create-Bot-From-Model active thread switching.",
            ]
        ),
        ReleaseChangelogEntry(
            version: "0.22.2",
            date: "2026-12-11",
            kind: .fix,
            title: "Conversation Text Selection & 1-Tap Copy Conversation",
            bullets: [
                "Enabled native text selection across every chat message and Markdown block alongside a 1-tap Copy conversation menu action.",
            ]
        ),
        ReleaseChangelogEntry(
            version: "0.22.1",
            date: "2026-12-11",
            kind: .fix,
            title: "Base Model Family Logos on Every Model Card",
            bullets: [
                "Rendered brand-family base model logo pills on every model card across Desktop, iOS, and Android.",
            ]
        ),
        ReleaseChangelogEntry(
            version: "0.22.0",
            date: "2026-12-11",
            kind: .feature,
            title: "Tailscale Computer Bridge, Dedicated Mobile Onboarding, Unified Per-Person Bots & NCM Badges",
            bullets: [
                "Added RemoteComputerClient over Tailscale/LAN TCP JSON-RPC and Connected Computers in Settings so you can view and chat with your Mac or Windows local Bots alongside Eigna Cloud Bots.",
                "Fixed organization switching on iOS by disabling implicit cookie-jar overrides, sending explicit Origin and protocol headers, preserving valid session cookies and memberships, and keeping personal Bots intact across org switches.",
                "Added encrypted EGS1 Bot Sync decryption so every personal Bot created on Desktop appears automatically on iOS.",
                "Replaced Desktop-copied onboarding with a dedicated 3-step Mobile-native flow (Language, Cloud Bots or Tailscale Computer Pairing, Ready).",
                "Added a metallic holographic purple NCM badge on NCM architecture model cards.",
            ]
        ),
        ReleaseChangelogEntry(
            version: "0.21.2",
            date: "2026-12-10",
            kind: .fix,
            title: "Native Mobile OAuth Sign-In, Official Brand Marks & Deep-Link Return Fix",
            bullets: [
                "Added official vector brand marks for Google, Apple, Microsoft, and GitHub on the sign-in screen, matching app.eigna.ai without generic icons or external-browser arrows.",
                "Added Microsoft as a 1-tap sign-in provider alongside Google, Apple, and GitHub.",
                "Fixed mobile OAuth deep-link handoff by sending return_id mobile so api.eigna.ai and app.eigna.ai redirect directly back to eigna://auth/callback?handoff_id=..., with shared Safari/Passkey/1Password sessions and .onOpenURL callback handling.",
            ]
        ),
        ReleaseChangelogEntry(
            version: "0.21.1",
            date: "2026-12-10",
            kind: .fix,
            title: "QR-Only Channel Pairing, Bot Context Menu & Models GPU/VRAM Cards",
            bullets: [
                "Redesigned Channels into a compact single-column QR-only pairing flow for WhatsApp, Signal, and Telegram with auto-generated QR codes, collapsible Advanced policy controls, and fixed pill wrapping overflow.",
                "Added a long-press Bot context menu in Chats to Pin or Unpin, Rename, or Delete Bots while protecting Orchestrator Bot, and sanitized legacy <think> tags from sidebar previews.",
                "Enhanced Models screen cards with GPU name, sanitized Machine ID, live color-coded VRAM usage bar, and precision/quantization badge (FP32, BF16, FP4, Sub-Quant).",
            ]
        ),
        ReleaseChangelogEntry(
            version: "0.21.0",
            date: "2026-12-10",
            kind: .feature,
            title: "Inline Candle Bars, Interactive Change-Request Canvas & Mobile Parity",
            bullets: [
                "Added native inline Candlestick Charts inside chat bubbles across Desktop GPUI, iOS SwiftUI, and Android Jetpack Compose, parsing fenced candles/ohlcv/candlestick/json blocks and raw OHLCV JSON objects with emerald bullish and coral bearish bars, Bid/Ask hairlines, 1.0%–5.0% Spread Guard bands, and forecast ranges.",
                "Added the Interactive Change-Request Canvas sheet with tap-to-inspect candle OHLC readouts, overlay toggle chips (Spread Guard, Forecast, Bid / Ask), 1-click quick-change chips, custom Bot edit instructions, and automatic live revisions when the Bot replies.",
                "Enabled Open in Canvas on strategy JSON, quoting configs, fenced canvas blocks, and multi-line code or markdown artifacts.",
                "Added the v0.21.0 What's New spotlight modal with matching hero artwork and synchronized EN, ES, and DE i18n packs.",
            ]
        ),
        ReleaseChangelogEntry(
            version: "0.20.1",
            date: "2026-12-09",
            kind: .fix,
            title: "Sub-Bots Hierarchy, Shared Parent VM & Clean Chat Output",
            bullets: [
                "Changed spawned autonomous agents into Sub-Bots owned by their parent Bot (hidden from the main Chats list, listed in the Bot Inspector Sub-Bots tab with Shared VM badges and live status).",
                "Enforced strict VM topology: Groups have no VM, only top-level Bots own 1 VM, and Sub-Bots always share their root parent Bot's exact VM.",
                "Extracted <think> blocks into a collapsible Thinking drawer and stripped raw control directives from visible chat messages and previews.",
            ]
        ),
        ReleaseChangelogEntry(
            version: "0.20.0",
            date: "2026-12-09",
            kind: .feature,
            title: "Native Figma & Blender Plugins, Language-First Onboarding, Calm Sidebar & i18n (EN · ES · DE)",
            bullets: [
                "Added the native Figma plugin (Personal Access Tokens, op:// references, Figma Desktop MCP, Figma Remote MCP) and native Blender 3D Studio plugin (127.0.0.1:9876 socket and Streamable HTTP MCP) with posting comments and bpy scripts gated in Needs you.",
                "Added 5-step Language-First Onboarding across Desktop, iOS, and Android with instant language selection, Needs you control preview, external harness setup (Claude Code, Codex, AGY, Cursor, Gemini CLI, Ollama / LM Studio), quick-jump plugins, and Settings replay.",
                "Collapsed the Desktop Bots sidebar by default on fresh installs with a top-left Show Bots toggle and Cmd/Ctrl+B shortcut.",
                "Added 1-JSON-per-language i18n packs (en.json, es.json, de.json) with an instant English, Español, and Deutsch picker in Settings across Desktop, iOS, and Android.",
            ]
        ),
        ReleaseChangelogEntry(
            version: "0.19.0",
            date: "2026-12-09",
            kind: .feature,
            title: "Instant Cloud microVM Taps & Native QR Channel Pairing",
            bullets: [
                "Tapping any awake Cloud microVM screen (inline or fullscreen) now auto-enables control immediately with aspect-fit coordinate mapping and emerald tap-ring feedback.",
                "Added native CoreImage QR Channel Pairing for WhatsApp and Signal linked devices plus Telegram Bot pairing in Plugins and Cloud VM views.",
                "Added DM Policy controls (Pairing, Allowlist, Disabled), 6-character sender request Approve/Dismiss queues, allowlist management, and mandatory Needs You outbound approval.",
                "Removed legacy browser shortcuts in favor of the native Channel Pairing sheet across iOS, Android, and Desktop.",
                "Unified Edel Markets (Finance & Trading) into the standard Plugins catalog using MainNet https://mcp.edel-api.xyz/mcp.",
            ]
        ),
        ReleaseChangelogEntry(
            version: "0.18.1",
            date: "2026-12-09",
            kind: .fix,
            title: "Native Ubuntu .deb Packages, Eigna Local Node Auto-Detection & Windows Signing Readiness",
            bullets: [
                "Added first-class Eigna Local Node (http://127.0.0.1:8400/v1, with EIGNA_LOCAL_NODE_URL override) auto-detection so local models auto-attach on startup and work in one click with any Bot.",
                "Added native Ubuntu .deb desktop packages for linux-amd64 and linux-arm64 with eigna:// and eigna-bots:// desktop handlers and zero libfuse2 dependency.",
                "Added conditional Azure Artifact Signing support to the Windows desktop release pipeline and lockstep v0.18.1 mobile builds across iOS and Android.",
            ]
        ),
        ReleaseChangelogEntry(
            version: "0.18.0",
            date: "2026-12-09",
            kind: .feature,
            title: "Pure Native iOS SwiftUI App, Multi-Account Workspace & 24/7 Cloud Routines",
            bullets: [
                "Rebuilt Eigna Bots for iOS in 100% pure native Swift 6 and SwiftUI with Security Keychain storage, native Markdown rendering, and PhotosPicker image attachments.",
                "Added 1-click browser OAuth for unified Google Workspace, multi-account Gmail, Google Calendar, Google Drive, Google Sheets, GitHub, Slack, Linear, and Stripe.",
                "Added Messaging suite plugins (WhatsApp Business, Telegram, Signal) with mandatory Needs You human approval, plus Zernio, X, Higgsfield, 1Password op:// references, and Streamable HTTP MCP discovery presets.",
                "Added persistent 24/7 Cloud Bot Routines with offline server-side execution and catch-up run history.",
                "Added zero-card Trial countdown banner and self-serve Stripe Customer Portal billing controls in Settings.",
            ]
        ),
        ReleaseChangelogEntry(
            version: "0.17.1",
            date: "2026-12-08",
            kind: .fix,
            title: "Windows Native GUI Subsystem & Fullscreen Interactive VM Screen",
            bullets: [
                "Configured the Windows desktop release binary with the native GUI subsystem and hidden background subprocess windows.",
                "Added Fullscreen expand and exit controls with aspect-fit letterbox-aware pointer mapping to Cloud VM Screen.",
            ]
        ),
        ReleaseChangelogEntry(
            version: "0.17.0",
            date: "2026-12-08",
            kind: .feature,
            title: "Per-Bot & Group Routines + 1-Click Browser OAuth Plugins",
            bullets: [
                "Moved Routines directly inside each Bot and Group panel with natural-language scheduling, cadence presets, Run now, Pause/Resume, and encrypted sync.",
                "Added 1-click browser OAuth connect for Gmail, GitHub, Slack, Linear, and Stripe via the Eigna OAuth broker.",
                "Added Edel Markets (Finance & Trading) plugin support and tail-first large transcript importing.",
            ]
        ),
        ReleaseChangelogEntry(
            version: "0.16.1",
            date: "2026-12-08",
            kind: .fix,
            title: "Polish Patch: Edit Modal Focus, Compact Bot Panel, Tables & Harness Spawning",
            bullets: [
                "Fixed Edit Bot focus, Look carousel navigation, and Hide/Show Orchestrator Bot controls.",
                "Added native Markdown table rendering, compact Bot panel with Eigna Cloud badges, and instant local voice preview caching.",
            ]
        ),
        ReleaseChangelogEntry(
            version: "0.16.0",
            date: "2026-12-08",
            kind: .feature,
            title: "Duplex Bot Voice, Skills, Models Create Bot & Open Zed",
            bullets: [
                "Added full-duplex Bot Voice mode with Aria, Atlas, owner voice cloning, and per-Bot persistent voices.",
                "Added per-Bot skills and commands discovery, Create Bot on Models cards, and Open Zed in Cloud VM Screen toolbars.",
                "Added the Minor/Major What's New feature spotlight modal and full Release Changelog viewer.",
            ]
        ),
    ]

    public static func normalizeVersion(_ raw: String) -> String {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmed.lowercased().hasPrefix("v") {
            return String(trimmed.dropFirst())
        }
        return trimmed
    }

    public static func parseSemver(_ raw: String) -> SemVer? {
        let normalized = normalizeVersion(raw)
        let core = normalized.split(whereSeparator: { $0 == "-" || $0 == "+" }).first.map(String.init) ?? ""
        let parts = core.split(separator: ".", omittingEmptySubsequences: false)
        guard parts.count == 3 else { return nil }
        guard parts.allSatisfy({ !$0.isEmpty && $0.allSatisfy(\.isNumber) }),
              let major = Int(parts[0]),
              let minor = Int(parts[1]),
              let patch = Int(parts[2]) else {
            return nil
        }
        return SemVer(major: major, minor: minor, patch: patch)
    }

    /// Returns `true` strictly for Minor (`x.Y.0`) and Major (`X.0.0`) releases (`patch == 0`).
    /// Patch hotfixes (`x.y.Z` where `Z > 0`) always return `false`.
    public static func isFeatureRelease(_ version: String) -> Bool {
        guard let semver = parseSemver(version) else { return false }
        return semver.patch == 0
    }

    public static func activeSpotlight(for version: String) -> FeatureSpotlight? {
        guard isFeatureRelease(version) else { return nil }
        let norm = normalizeVersion(version)
        return featureSpotlights.first(where: { $0.version == norm })
    }

    /// Pure gate deciding whether to present the "What's New" Feature Spotlight modal.
    /// Never triggers when logged out, never triggers on patch releases, and never repeats once seen.
    public static func shouldShowFeatureModal(
        currentVersion: String,
        lastSeenVersion: String?,
        isLoggedIn: Bool = true,
        hasSpotlight: Bool? = nil
    ) -> Bool {
        guard isLoggedIn, isFeatureRelease(currentVersion) else { return false }
        let spotlightAvailable = hasSpotlight ?? (activeSpotlight(for: currentVersion) != nil)
        guard spotlightAvailable else { return false }
        let currentNorm = normalizeVersion(currentVersion)
        let seenNorm = lastSeenVersion.map(normalizeVersion)
        return seenNorm != currentNorm
    }
}
