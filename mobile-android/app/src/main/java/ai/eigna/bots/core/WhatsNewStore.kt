package ai.eigna.bots.core

/**
 * Strict SemVer "What's New" Feature Spotlight Modal gate.
 *
 * Minor (`x.Y.0`) and Major (`X.0.0`) releases present the compact Feature Spotlight modal once
 * after login (gated by `last_seen_feature_modal_version`, never behind the mandatory login gate).
 * Patch hotfixes (`x.y.Z` where `Z > 0`) MUST NEVER show the modal and belong strictly in the
 * full Release Changelog viewer.
 */
enum class ReleaseKind {
    FEATURE,
    FIX,
}

data class FeatureHighlight(
    val id: String,
    val title: String,
    val detail: String,
)

data class FeatureSpotlight(
    val version: String,
    val eyebrow: String,
    val headline: String,
    val summary: String,
    val primaryCtaLabel: String,
    val highlights: List<FeatureHighlight>,
)

data class ReleaseChangelogEntry(
    val version: String,
    val date: String,
    val kind: ReleaseKind,
    val title: String,
    val bullets: List<String>,
)

data class SemverTriple(
    val major: Int,
    val minor: Int,
    val patch: Int,
)

object WhatsNewStore {
    const val CURRENT_APP_VERSION: String = "0.24.0"
    const val PREF_KEY_LAST_SEEN: String = "last_seen_feature_modal_version"

    val FEATURE_SPOTLIGHTS: List<FeatureSpotlight> = listOf(
        FeatureSpotlight(
            version = "0.24.0",
            eyebrow = "v0.24.0 · What's new",
            headline = "Secretary Bot: Second Brain, Contact Map & Call Notes",
            summary = "Unify your cross-harness memory, scan full Telegram history locally after standard pairing, cross-map LinkedIn career moves on an interactive Relationship Map, and capture Granola-style structured call notes.",
            primaryCtaLabel = "Got it",
            highlights = listOf(
                FeatureHighlight(
                    id = "joined-cross-harness-memory",
                    title = "Joined Cross-Harness Memory & Secretary Bot",
                    detail = "Auto-import local Claude Code, Codex, AGY, Cursor, and ChatGPT history into a per-account encrypted Second Brain with an Own Model vs Massive Context benchmark proof.",
                ),
                FeatureHighlight(
                    id = "gated-telegram-history-scan",
                    title = "Gated Telegram Full-History Scanner",
                    detail = "Pair Telegram with our standard pairing flow to unlock local sealed full-history scanning with live progress and automatic commitment extraction.",
                ),
                FeatureHighlight(
                    id = "linkedin-contact-map",
                    title = "LinkedIn Contact Map & Second-Brain Tasks",
                    detail = "Cross-map LinkedIn Connections.csv onto your Telegram contacts to flag career moves and check off follow-ups in the Brain tab.",
                ),
                FeatureHighlight(
                    id = "granola-call-notes",
                    title = "Granola-Style Call Listener & Notetaker",
                    detail = "Record calls and summarize Key Points, Decisions, Commitments, and Follow-Up Tasks automatically via eigna-base.",
                ),
            ),
        ),
        FeatureSpotlight(
            version = "0.23.0",
            eyebrow = "v0.23.0 · What's new",
            headline = "Rich Clipboard Asset Paste & Full Conversation Selection",
            summary = "Paste images, videos, audio clips, and documents straight from the clipboard with crisp inline previews, select across every message, and copy full conversations in one tap.",
            primaryCtaLabel = "Got it",
            highlights = listOf(
                FeatureHighlight(
                    id = "clipboard-asset-paste",
                    title = "Rich Clipboard Asset Paste",
                    detail = "Tap Paste in the chat composer to attach images, videos, audio clips, PDFs, and documents from the Android clipboard with inline thumbnails, badges, and sizes.",
                ),
                FeatureHighlight(
                    id = "inline-media-previews",
                    title = "Crisp Inline Composer Previews",
                    detail = "Inspect image thumbnails, video play badges, audio waveform chips, and document type badges with 1-tap removal before sending.",
                ),
                FeatureHighlight(
                    id = "full-conversation-copy",
                    title = "Full Conversation Selection & Copy",
                    detail = "Select text across any message bubble or copy the full sanitized conversation straight from the chat menu.",
                ),
                FeatureHighlight(
                    id = "instant-bot-creation-sync",
                    title = "Instant Bot Creation Switching",
                    detail = "New Bots created from Models stay synced and aligned across Desktop, iOS, and Android.",
                ),
            ),
        ),
        FeatureSpotlight(
            version = "0.22.0",
            eyebrow = "v0.22.0 · What's new",
            headline = "Tailscale Computer Bridge, Unified Bots & NCM Badges",
            summary = "Pair your Mac or Windows computer over Tailscale to control local Bots right from Android, keep all your personal Bots synced across organizations, onboard in 3 mobile-native steps, and spot NCM models with a metallic purple badge.",
            primaryCtaLabel = "Got it",
            highlights = listOf(
                FeatureHighlight(
                    id = "tailscale-computer-bridge",
                    title = "Tailscale Computer Bridge",
                    detail = "Connect directly to your Mac or Windows running Eigna Bots over Tailscale and chat with local Bots alongside Eigna Cloud Bots.",
                ),
                FeatureHighlight(
                    id = "unified-per-person-bots",
                    title = "Unified Per-Person Bots",
                    detail = "All of your Bots sync from Desktop to Mobile and stay intact whenever you switch organizations.",
                ),
                FeatureHighlight(
                    id = "mobile-native-onboarding",
                    title = "Dedicated 3-Step Mobile Onboarding",
                    detail = "Choose your language, pick Eigna Cloud Bots or pair your computer over Tailscale, and open your Bots immediately.",
                ),
                FeatureHighlight(
                    id = "ncm-metallic-badge",
                    title = "Metallic Purple NCM Model Badge",
                    detail = "NCM architecture models now feature a signature holographic metallic purple badge on the Models screen.",
                ),
            ),
        ),
        FeatureSpotlight(
            version = "0.21.0",
            eyebrow = "v0.21.0 · What's new",
            headline = "Inline Candle Bars & Interactive Change-Request Canvas",
            summary = "Render crisp candlestick charts right inside chat with Bid/Ask, Spread Guard, and forecast overlays, then open any chart, strategy JSON, or document in Canvas to request targeted Bot changes.",
            primaryCtaLabel = "Got it",
            highlights = listOf(
                FeatureHighlight(
                    id = "inline-candle-charts",
                    title = "Inline Candlestick Charts in Chat",
                    detail = "View OHLC candle bars with Bid/Ask hairlines, 1.0%–5.0% Spread Guard bands, and forecast ranges right inside Bot replies.",
                ),
                FeatureHighlight(
                    id = "interactive-canvas-revisions",
                    title = "Interactive Canvas & Live Revisions",
                    detail = "Tap Open in Canvas on any chart, quoting config, or code block to inspect bars or lines and watch revisions refresh automatically.",
                ),
                FeatureHighlight(
                    id = "targeted-change-requests",
                    title = "Targeted Change Requests",
                    detail = "Focus any candle bar or line, toggle overlays, and send 1-click or custom change instructions straight to your active Bot.",
                ),
                FeatureHighlight(
                    id = "lockstep-mobile-parity",
                    title = "Lockstep Native iOS & Android Parity",
                    detail = "Native SwiftUI Canvas charts on iOS and Jetpack Compose Canvas charts on Android with identical change-request sheets and EN/ES/DE packs.",
                ),
            ),
        ),
        FeatureSpotlight(
            version = "0.20.0",
            eyebrow = "v0.20.0 · What's new",
            headline = "Creative Plugins, Language-First Onboarding & Calm Workspace",
            summary = "Connect native Figma and Blender plugins with Needs you approval, onboard in English, Spanish, or German with 1-click harness setup, and start in a calm workspace.",
            primaryCtaLabel = "Got it",
            highlights = listOf(
                FeatureHighlight(
                    id = "native-figma-blender-plugins",
                    title = "Native Figma & Blender Plugins",
                    detail = "Inspect Figma files, design tokens, and live Blender 3D scenes while keeping comments and bpy scripts gated in Needs you.",
                ),
                FeatureHighlight(
                    id = "language-first-onboarding-harnesses",
                    title = "Language-First Onboarding & Harness Setup",
                    detail = "Start in your language and connect Claude Code, Codex, AGY, Cursor, Gemini CLI, or Ollama / LM Studio in one click.",
                ),
                FeatureHighlight(
                    id = "calm-default-workspace",
                    title = "Calm Default Workspace",
                    detail = "The Bots sidebar starts hidden on first visit on Desktop to reduce visual noise and opens anytime from the top-left button or Cmd/Ctrl+B.",
                ),
                FeatureHighlight(
                    id = "multi-language-i18n",
                    title = "Multi-Language i18n (EN · ES · DE)",
                    detail = "Switch instantly between English, Español, and Deutsch in Settings using clean 1-JSON-per-language packs across Desktop, iOS, and Android.",
                ),
            ),
        ),
        FeatureSpotlight(
            version = "0.19.0",
            eyebrow = "v0.19.0 · What's new",
            headline = "Instant Cloud microVM Clicks & Native QR Channel Pairing",
            summary = "Tap any awake Cloud microVM screen to click immediately with crisp emerald ring feedback, and link WhatsApp, Signal, and Telegram natively with Compose QR pairing and sender approval queues.",
            primaryCtaLabel = "Explore v0.19.0",
            highlights = listOf(
                FeatureHighlight(
                    id = "instant-vm-taps",
                    title = "Instant Cloud microVM Taps",
                    detail = "Tapping any awake Cloud VM screen auto-enables control immediately with aspect-fit coordinates, tactile emerald ring feedback, and race-free screen updates.",
                ),
                FeatureHighlight(
                    id = "native-qr-channels",
                    title = "Native QR Channel Pairing",
                    detail = "Link WhatsApp and Signal devices by scanning a crisp native QR code directly inside Eigna Bots alongside Telegram Bot pairing.",
                ),
                FeatureHighlight(
                    id = "pairing-security-queue",
                    title = "DM Policy & Sender Approvals",
                    detail = "Choose Pairing, Allowlist, or Disabled mode, approve or dismiss 6-character sender codes in 1 tap, and keep Needs you outbound approval active.",
                ),
                FeatureHighlight(
                    id = "lockstep-parity",
                    title = "Lockstep Desktop, iOS & Android Parity",
                    detail = "Unified v0.19.0 experience across Rust GPUI Desktop, pure SwiftUI iOS, and pure Kotlin Jetpack Compose Android.",
                ),
            ),
        ),
        FeatureSpotlight(
            version = "0.18.0",
            eyebrow = "v0.18.0 · What's new",
            headline = "Pure Native Android, 24/7 Cloud Routines & Messaging Suite",
            summary = "Eigna Bots for Android is now 100% pure native Kotlin and Jetpack Compose with 24/7 Cloud Routines, 1-click OAuth Google Workspace, WhatsApp/Telegram/Signal plugins, 1Password references, and instant Free Trial billing.",
            primaryCtaLabel = "Explore v0.18.0",
            highlights = listOf(
                FeatureHighlight(
                    id = "native-kotlin-compose",
                    title = "100% Native Kotlin & Jetpack Compose",
                    detail = "Hardware-accelerated Material 3 obsidian and daylight surfaces, Android Keystore encrypted storage, and dynamic org brand accent theming.",
                ),
                FeatureHighlight(
                    id = "cloud-routines-247",
                    title = "24/7 Cloud Routines & Run History",
                    detail = "Schedule autonomous Bot and Group routines directly on Eigna Cloud with 1-click cadence presets, Run now, and live run logs.",
                ),
                FeatureHighlight(
                    id = "workspace-messaging-plugins",
                    title = "Google Workspace, Messaging & MCP Presets",
                    detail = "1-click Chrome Custom Tabs OAuth for Multi-Gmail, Calendar, Drive, Sheets, GitHub, Slack, Linear, Stripe, plus WhatsApp, Telegram, Signal, 1Password op:// refs, and Streamable HTTP MCP presets.",
                ),
                FeatureHighlight(
                    id = "trial-billing-portal",
                    title = "Free Trial & Stripe Billing Portal",
                    detail = "Track active trial days remaining with zero card required and manage cloud billing in one tap.",
                ),
            ),
        ),
        FeatureSpotlight(
            version = "0.17.0",
            eyebrow = "v0.17.0 · What's new",
            headline = "Bot & Group Routines + 1-Click Browser Plugins",
            summary = "Schedule 24/7 autonomous routines directly inside every Bot or Group and connect Gmail, GitHub, Slack, Linear, and Stripe in one click.",
            primaryCtaLabel = "Got it",
            highlights = listOf(
                FeatureHighlight(
                    id = "bot-group-routines",
                    title = "Per-Bot & Group Routines",
                    detail = "Schedule 24/7 autonomous routines directly inside each Bot or Group panel (Routines tab), synced across Desktop and Mobile.",
                ),
                FeatureHighlight(
                    id = "one-click-oauth-plugins",
                    title = "1-Click Browser OAuth Plugins",
                    detail = "Connect Gmail, GitHub, Slack, Linear, and Stripe directly in your browser with zero manual Client IDs or pasted tokens.",
                ),
                FeatureHighlight(
                    id = "edel-markets-tail-imports",
                    title = "Edel Markets & Tail Imports",
                    detail = "Finance & Trading plugin support plus tail-first large transcript importing.",
                ),
            ),
        ),
        FeatureSpotlight(
            version = "0.16.0",
            eyebrow = "v0.16.0 · What's new",
            headline = "Duplex Bot Voice, Skills & Zed in Cloud VMs",
            summary = "Every Bot can now speak in its own persistent voice, run slash commands, and open Zed live on Screen.",
            primaryCtaLabel = "Got it",
            highlights = listOf(
                FeatureHighlight(
                    id = "duplex-voice",
                    title = "Duplex Bot Voice & Voice Cloning",
                    detail = "Speak live with Aria, Atlas, or clone your own voice per Bot in Settings.",
                ),
                FeatureHighlight(
                    id = "slash-commands",
                    title = "Bot Skills, Commands & / Autocomplete",
                    detail = "Trigger Bot and built-in slash commands right from the chat composer.",
                ),
                FeatureHighlight(
                    id = "models-create-bot",
                    title = "Models to Create Bot",
                    detail = "Launch a pre-bound specialist Bot directly from any model card.",
                ),
                FeatureHighlight(
                    id = "cloud-vm-zed",
                    title = "Open Zed inside Cloud VMs",
                    detail = "Launch open-source Zed right from the Cloud VM Screen toolbar.",
                ),
            ),
        ),
    )

    val RELEASE_CHANGELOG: List<ReleaseChangelogEntry> = listOf(
        ReleaseChangelogEntry(
            version = "0.24.0",
            date = "2026-12-11",
            kind = ReleaseKind.FEATURE,
            title = "Secretary Bot (Founder & CEO): Joined Cross-Harness Memory, Contact Map & Call Notes",
            bullets = listOf(
                "Added per-account Joined Cross-Harness Memory with Own Model vs Massive Context benchmark proof and Founder / CEO Secretary Bot template.",
                "Added mandatory Telegram pairing gate unlocking local full-history scanning with live progress and commitment extraction.",
                "Added LinkedIn Connections.csv cross-mapping with career-change flags, visual Relationship Map, and checkable Second-Brain Follow-Ups & Call Notes in the Brain tab.",
            ),
        ),
        ReleaseChangelogEntry(
            version = "0.23.0",
            date = "2026-12-11",
            kind = ReleaseKind.FEATURE,
            title = "Rich Clipboard Asset Paste with Inline Previews & Create-Bot Thread Sync",
            bullets = listOf(
                "Added 1-tap Paste from Clipboard in the Android chat composer reading images, videos, audio clips, PDFs, and content:// URIs from ClipboardManager with crisp inline thumbnails, play/audio/document badges, file sizes, and remove controls.",
                "Synced with Desktop v0.23.0 cross-OS clipboard copy/paste and atomic Create-Bot-From-Model active thread switching.",
            ),
        ),
        ReleaseChangelogEntry(
            version = "0.22.2",
            date = "2026-12-11",
            kind = ReleaseKind.FIX,
            title = "Conversation Text Selection & 1-Tap Copy Conversation",
            bullets = listOf(
                "Wrapped chat bubbles in SelectionContainer for native text selection alongside a 1-tap Copy conversation menu action.",
            ),
        ),
        ReleaseChangelogEntry(
            version = "0.22.1",
            date = "2026-12-11",
            kind = ReleaseKind.FIX,
            title = "Base Model Family Logos on Every Model Card",
            bullets = listOf(
                "Rendered brand-family base model logo pills on every model card across Desktop, iOS, and Android.",
            ),
        ),
        ReleaseChangelogEntry(
            version = "0.22.0",
            date = "2026-12-11",
            kind = ReleaseKind.FEATURE,
            title = "Tailscale Computer Bridge, Dedicated Mobile Onboarding, Unified Per-Person Bots & NCM Badges",
            bullets = listOf(
                "Added RemoteComputerClient over Tailscale/LAN TCP JSON-RPC and Connected Computers in Settings so you can view and chat with your Mac or Windows local Bots alongside Eigna Cloud Bots.",
                "Fixed organization switching on Android by enforcing NO_COOKIES on OkHttp, sending explicit Origin and protocol headers, preserving valid session cookies and memberships, and keeping personal Bots intact across org switches.",
                "Added encrypted EGS1 Bot Sync decryption so every personal Bot created on Desktop appears automatically on Android.",
                "Replaced Desktop-copied onboarding with a dedicated 3-step Mobile-native flow (Language, Cloud Bots or Tailscale Computer Pairing, Ready).",
                "Added a metallic holographic purple NCM badge on NCM architecture model cards.",
            ),
        ),
        ReleaseChangelogEntry(
            version = "0.21.2",
            date = "2026-12-10",
            kind = ReleaseKind.FIX,
            title = "Native Mobile OAuth Sign-In, Official Brand Marks & Deep-Link Return Fix",
            bullets = listOf(
                "Added official vector brand marks for Google, Apple, Microsoft, and GitHub on the sign-in screen, matching app.eigna.ai.",
                "Added Microsoft as a 1-tap sign-in provider alongside Google, Apple, and GitHub.",
                "Fixed mobile OAuth deep-link handoff by sending return_id mobile so api.eigna.ai and app.eigna.ai redirect directly back to eigna://auth/callback?handoff_id=....",
            ),
        ),
        ReleaseChangelogEntry(
            version = "0.21.1",
            date = "2026-12-10",
            kind = ReleaseKind.FIX,
            title = "QR-Only Channel Pairing, Bot Context Menu & Models GPU/VRAM Cards",
            bullets = listOf(
                "Redesigned Channels into a compact single-column QR-only pairing flow for WhatsApp, Signal, and Telegram with auto-generated QR codes, collapsible Advanced policy controls, and fixed pill wrapping overflow.",
                "Added a long-press Bot context menu in Chats to Pin or Unpin, Rename, or Delete Bots while protecting Orchestrator Bot, and sanitized legacy <think> tags from sidebar previews.",
                "Enhanced Models screen cards with GPU name, sanitized Machine ID, live color-coded VRAM usage bar, and precision/quantization badge (FP32, BF16, FP4, Sub-Quant).",
            ),
        ),
        ReleaseChangelogEntry(
            version = "0.21.0",
            date = "2026-12-10",
            kind = ReleaseKind.FEATURE,
            title = "Inline Candle Bars, Interactive Change-Request Canvas & Mobile Parity",
            bullets = listOf(
                "Added native inline Candlestick Charts inside chat bubbles across Desktop GPUI, iOS SwiftUI, and Android Jetpack Compose, parsing fenced candles/ohlcv/candlestick/json blocks and raw OHLCV JSON objects with emerald bullish and coral bearish bars, Bid/Ask hairlines, 1.0%–5.0% Spread Guard bands, and forecast ranges.",
                "Added the Interactive Change-Request Canvas sheet with tap-to-inspect candle OHLC readouts, overlay toggle chips (Spread Guard, Forecast, Bid / Ask), 1-click quick-change chips, custom Bot edit instructions, and automatic live revisions when the Bot replies.",
                "Enabled Open in Canvas on strategy JSON, quoting configs, fenced canvas blocks, and multi-line code or markdown artifacts.",
                "Added the v0.21.0 What's New spotlight modal with matching hero artwork and synchronized EN, ES, and DE i18n packs.",
            ),
        ),
        ReleaseChangelogEntry(
            version = "0.20.1",
            date = "2026-12-09",
            kind = ReleaseKind.FIX,
            title = "Auto-Running Sub-Bots, Shared Parent VM, Clean Chat Output & Official Edel Logo",
            bullets = listOf(
                "Autonomous spawned agents now create Sub-Bots under their parent Bot instead of cluttering the top-level Bots list, auto-dispatch immediately in parallel, and appear in the Bot Inspector Sub-Bots tab.",
                "Enforced strict VM ownership across Desktop, iOS, and Android: Groups never own a VM, top-level Bots own 1 VM, and Sub-Bots always share their parent Bot's exact VM.",
                "Extracted inline <think> tags into the collapsible Thinking drawer, stripped raw control directives from visible chat, and added anti-hallucination guardrails before Sub-Bot results arrive.",
                "Updated Edel Markets in Plugins with the official Edel logo.",
            ),
        ),
        ReleaseChangelogEntry(
            version = "0.20.0",
            date = "2026-12-09",
            kind = ReleaseKind.FEATURE,
            title = "Native Figma & Blender Plugins, Language-First Onboarding, Calm Sidebar & i18n (EN · ES · DE)",
            bullets = listOf(
                "Added the native Figma plugin (Personal Access Tokens, op:// references, Figma Desktop MCP, Figma Remote MCP) and native Blender 3D Studio plugin (127.0.0.1:9876 socket and Streamable HTTP MCP) with posting comments and bpy scripts gated in Needs you.",
                "Added 5-step Language-First Onboarding across Desktop, iOS, and Android with instant language selection, Needs you control preview, external harness setup (Claude Code, Codex, AGY, Cursor, Gemini CLI, Ollama / LM Studio), quick-jump plugins, and Settings replay.",
                "Collapsed the Desktop Bots sidebar by default on fresh installs with a top-left Show Bots toggle and Cmd/Ctrl+B shortcut.",
                "Added 1-JSON-per-language i18n packs (en.json, es.json, de.json) with an instant English, Español, and Deutsch switcher in Settings across Desktop, iOS, and Android.",
            ),
        ),
        ReleaseChangelogEntry(
            version = "0.19.0",
            date = "2026-12-09",
            kind = ReleaseKind.FEATURE,
            title = "Instant Cloud microVM Taps & Native QR Channel Pairing",
            bullets = listOf(
                "Tapping any awake Cloud microVM screen (inline or fullscreen) now auto-enables control immediately with aspect-fit coordinate mapping and crisp emerald tap-ring feedback.",
                "Added native Jetpack Compose QR Channel Pairing for WhatsApp and Signal linked devices plus Telegram Bot pairing in Plugins and Cloud VM views.",
                "Added DM Policy controls (Pairing, Allowlist, Disabled), 6-character sender request Approve/Dismiss queues, allowlist management, and mandatory Needs you outbound approval.",
                "Removed legacy browser shortcuts in favor of the native Channel Pairing sheet across Android, iOS, and Desktop.",
                "Unified Edel Markets (Finance & Trading) into the standard Plugins catalog using MainNet https://mcp.edel-api.xyz/mcp.",
            ),
        ),
        ReleaseChangelogEntry(
            version = "0.18.1",
            date = "2026-12-09",
            kind = ReleaseKind.FIX,
            title = "Native Ubuntu .deb Packages, Eigna Local Node Auto-Detection & Windows Signing Readiness",
            bullets = listOf(
                "Added first-class Eigna Local Node (http://127.0.0.1:8400/v1, with EIGNA_LOCAL_NODE_URL override) auto-detection so local models auto-attach on startup and work in one click with any Bot.",
                "Added native Ubuntu .deb desktop packages for linux-amd64 and linux-arm64 with eigna:// and eigna-bots:// desktop handlers and zero libfuse2 dependency.",
                "Added conditional Azure Artifact Signing support to the Windows desktop release pipeline and lockstep v0.18.1 mobile builds across iOS and Android.",
            ),
        ),
        ReleaseChangelogEntry(
            version = "0.18.0",
            date = "2026-12-09",
            kind = ReleaseKind.FEATURE,
            title = "Native Kotlin & Jetpack Compose App, 24/7 Cloud Routines, Workspace Plugins & Trial Billing",
            bullets = listOf(
                "Rebuilt Eigna Bots for Android in 100% pure native Kotlin 2 and Jetpack Compose Material 3 with Android Keystore AES256-GCM secret storage.",
                "Added 24/7 Cloud Routines backed by /v1/bots/routines with live run history, instant Run now, and per-Bot/Group schedules.",
                "Added unified Google Workspace 1-click OAuth (Multi-Gmail, Calendar, Drive, Sheets), Messaging Suite (WhatsApp, Telegram, Signal with Needs you alerts), Social & Creative plugins (Zernio, X, Higgsfield), 1Password op:// reference safety, and Streamable HTTP MCP presets.",
                "Added Cloud Trial status visibility (No card required) and 1-tap Stripe Customer Portal management in Settings.",
            ),
        ),
        ReleaseChangelogEntry(
            version = "0.17.1",
            date = "2026-12-08",
            kind = ReleaseKind.FIX,
            title = "Windows Native GUI Subsystem & Fullscreen Interactive VM Screen",
            bullets = listOf(
                "Configured the Windows desktop release binary with the native GUI subsystem so launching Eigna Bots never flashes a stray terminal window.",
                "Added Fullscreen buttons across Cloud VM Screen toolbars with letterbox-aware click and touch accuracy.",
                "Added fullscreen expand and exit toggle with aspect-fit touch mapping to Mobile Eigna Cloud Screen.",
            ),
        ),
        ReleaseChangelogEntry(
            version = "0.17.0",
            date = "2026-12-08",
            kind = ReleaseKind.FEATURE,
            title = "Per-Bot & Group Routines + 1-Click Browser OAuth Plugins",
            bullets = listOf(
                "Moved Routines directly inside each Bot and each Group panel with natural-language scheduling, 1-click cadence presets, Run now, Pause/Resume, and encrypted cross-device sync.",
                "Added 1-click browser OAuth connect for Gmail, GitHub, Slack, Linear, and Stripe via the Eigna OAuth broker with automatic token refresh.",
                "Added Edel Markets (Finance & Trading) plugin support and tail-first large transcript importing.",
            ),
        ),
        ReleaseChangelogEntry(
            version = "0.16.1",
            date = "2026-12-08",
            kind = ReleaseKind.FIX,
            title = "Polish Patch: Edit Modal Focus, Compact Bot Panel, Tables & Harness Spawning",
            bullets = listOf(
                "Fixed Edit Bot modal input focus, Look carousel navigation across all 11 looks, and Hide/Show Orchestrator Bot controls.",
                "Fixed Orchestrator Bot external harness spawning behind the Privacy Firewall.",
                "Added native Markdown table rendering, snug user image bubbles, Eigna Labs marks on model cards, and instant local voice preview caching.",
            ),
        ),
        ReleaseChangelogEntry(
            version = "0.16.0",
            date = "2026-12-08",
            kind = ReleaseKind.FEATURE,
            title = "Duplex Bot Voice, Skills, Models Create Bot & Open Zed",
            bullets = listOf(
                "Added full-duplex Bot Voice mode with Aria, Atlas, owner voice cloning, and per-Bot persistent voices synced across devices.",
                "Added per-Bot skills and slash commands with / autocomplete.",
                "Replaced Use with Create Bot on Models cards and added Open Zed to Cloud VM Screen toolbars.",
                "Added the Minor/Major What's New feature spotlight modal and full Release Changelog viewer.",
            ),
        ),
    )

    fun normalizeVersionStr(version: String): String =
        version.trim().removePrefix("v").removePrefix("V")

    fun parseSemver(version: String): SemverTriple? {
        val core = normalizeVersionStr(version).substringBefore('-').substringBefore('+')
        val parts = core.split('.')
        if (parts.size != 3) return null
        val nums = parts.map { part ->
            if (part.isNotEmpty() && part.all { it.isDigit() }) part.toIntOrNull() else null
        }
        val major = nums[0] ?: return null
        val minor = nums[1] ?: return null
        val patch = nums[2] ?: return null
        return SemverTriple(major = major, minor = minor, patch = patch)
    }

    /**
     * Returns true ONLY for Minor (`x.Y.0`) and Major (`X.0.0`) feature releases (`patch == 0`).
     * Patch hotfixes (`x.y.Z` where `Z > 0`) ALWAYS return false.
     */
    fun isFeatureRelease(version: String): Boolean {
        val parsed = parseSemver(version) ?: return false
        return parsed.patch == 0
    }

    /**
     * Pure gate deciding whether to show the compact What's New Spotlight modal.
     * Never triggers when logged out, never triggers on patch releases, and never repeats once seen.
     */
    fun shouldShowFeatureModal(
        currentVersion: String,
        lastSeenVersion: String?,
        isLoggedIn: Boolean,
        hasSpotlight: Boolean = activeSpotlightFor(currentVersion) != null,
    ): Boolean {
        if (!isLoggedIn || !hasSpotlight || !isFeatureRelease(currentVersion)) {
            return false
        }
        val currentNorm = normalizeVersionStr(currentVersion)
        val seenNorm = lastSeenVersion?.takeIf { it.isNotBlank() }?.let(::normalizeVersionStr)
        return seenNorm != currentNorm
    }

    fun activeSpotlightFor(version: String): FeatureSpotlight? {
        if (!isFeatureRelease(version)) return null
        val norm = normalizeVersionStr(version)
        return FEATURE_SPOTLIGHTS.firstOrNull { it.version == norm }
    }
}
