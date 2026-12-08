/**
 * Strict SemVer "What's New" Feature Spotlight Modal gate (Minor `x.Y.0` and Major `X.0.0`
 * releases ONLY) and chronological Release Changelog catalog.
 *
 * Patch hotfixes (`x.y.Z` where `Z > 0`) MUST NEVER trigger the modal and belong exclusively
 * in the full Release Changelog viewer.
 */

export type ReleaseKind = "feature" | "fix";

export interface FeatureHighlight {
  id: string;
  title: string;
  detail: string;
}

export interface FeatureSpotlight {
  version: string;
  eyebrow: string;
  headline: string;
  summary: string;
  primaryCtaLabel: string;
  highlights: readonly FeatureHighlight[];
}

export interface ReleaseChangelogEntry {
  version: string;
  date: string;
  kind: ReleaseKind;
  title: string;
  bullets: readonly string[];
}

export const FEATURE_SPOTLIGHTS: readonly FeatureSpotlight[] = [
  {
    version: "0.17.0",
    eyebrow: "v0.17.0 · What's new",
    headline: "Bot & Group Routines + 1-Click Browser Plugins",
    summary:
      "Schedule 24/7 autonomous routines directly inside every Bot or Group and connect Gmail, GitHub, Slack, Linear, and Stripe in one click.",
    primaryCtaLabel: "Got it",
    highlights: [
      {
        id: "bot-group-routines",
        title: "Per-Bot & Group Routines",
        detail:
          "Schedule 24/7 autonomous routines directly inside each Bot or Group panel (Routines tab), synced across Desktop and Mobile.",
      },
      {
        id: "one-click-oauth-plugins",
        title: "1-Click Browser OAuth Plugins",
        detail:
          "Connect Gmail, GitHub, Slack, Linear, and Stripe directly in your browser with zero manual Client IDs or pasted tokens.",
      },
      {
        id: "edel-markets-tail-imports",
        title: "Edel Markets MCP & Tail Imports",
        detail:
          "Dedicated Finance & Trading MCP branding plus tail-first large transcript importing in Settings -> Imports.",
      },
    ],
  },
  {
    version: "0.16.0",
    eyebrow: "v0.16.0 · What's new",
    headline: "Duplex Bot Voice, Skills & Zed in Cloud VMs",
    summary:
      "Every Bot can now speak in its own persistent voice, run slash commands, and open Zed live on Screen.",
    primaryCtaLabel: "Got it",
    highlights: [
      {
        id: "duplex-voice",
        title: "Duplex Bot Voice & Voice Cloning",
        detail:
          "Speak live with Aria, Atlas, or clone your own voice per Bot in Settings.",
      },
      {
        id: "slash-commands",
        title: "Bot Skills, Commands & / Autocomplete",
        detail:
          "Trigger Bot and built-in slash commands right from the chat composer.",
      },
      {
        id: "models-create-bot",
        title: "Models to Create Bot",
        detail:
          "Launch a pre-bound specialist Bot directly from any model card.",
      },
      {
        id: "cloud-vm-zed",
        title: "Open Zed inside Cloud VMs",
        detail:
          "Launch open-source Zed right from the Cloud VM Screen toolbar.",
      },
    ],
  },
];

export const RELEASE_CHANGELOG: readonly ReleaseChangelogEntry[] = [
  {
    version: "0.17.1",
    date: "2026-12-08",
    kind: "fix",
    title: "Windows Native GUI Subsystem & Fullscreen Interactive VM Screen",
    bullets: [
      "Configured the Windows desktop release binary with the native GUI subsystem and hidden background subprocess windows so launching Eigna Bots never opens or flashes a stray terminal window.",
      "Added prominent Fullscreen buttons across the Cloud VM Screen toolbar, floating viewport corner, and bottom bar beside Take over, upgrading the expanded VM workspace to 96% x 94% with letterbox-aware click accuracy.",
      "Added a fullscreen expand and exit toggle with aspect-fit touch mapping to the Mobile Eigna Cloud Screen sheet.",
    ],
  },
  {
    version: "0.17.0",
    date: "2026-12-08",
    kind: "feature",
    title: "Per-Bot & Group Routines + 1-Click Browser OAuth Plugins",
    bullets: [
      "Moved Routines directly inside each Bot and each Group panel (Routines tab) with natural-language scheduling, 1-click cadence presets, Run now, Pause/Resume, and encrypted cross-device sync.",
      "Added 1-click browser OAuth connect for Gmail, GitHub, Slack, Linear, and Stripe via the Eigna OAuth broker with automatic token refresh and collapsed Advanced manual connect.",
      "Added dedicated Edel Markets MCP (Finance & Trading) branding and tail-first large transcript importing in Settings -> Imports.",
    ],
  },
  {
    version: "0.16.1",
    date: "2026-12-08",
    kind: "fix",
    title: "Polish Patch: Edit Modal Focus, Compact Bot Panel, Tables & Harness Spawning",
    bullets: [
      "Fixed Edit Bot modal input focus, Look carousel navigation across all 11 looks, and Hide/Show Orchestrator Bot sidebar controls.",
      "Fixed Orchestrator Bot external harness spawning in English and Spanish behind the Privacy Firewall.",
      "Added native Markdown table rendering, snug user image bubbles on wide screens, Eigna Labs marks on all Eigna model cards, compact Bot panel with Eigna Cloud badges, instant local voice preview caching, Edel Markets MCP branding, and tail-reading for large local session imports.",
    ],
  },
  {
    version: "0.16.0",
    date: "2026-12-08",
    kind: "feature",
    title: "Duplex Bot Voice, Skills, Models Create Bot & Open Zed",
    bullets: [
      "Added full-duplex Bot Voice mode with Aria, Atlas, owner voice cloning, and per-Bot persistent voices synced across devices.",
      "Added per-Bot skills/ and commands/ folders with host and harness discovery and / slash-command autocomplete.",
      "Replaced Use with Create Bot on Models cards and added Open Zed to Cloud VM Screen toolbars.",
      "Added the Minor/Major What's New feature spotlight modal and full Release Changelog viewer.",
    ],
  },
  {
    version: "0.15.0",
    date: "2026-12-08",
    kind: "feature",
    title: "Bot Studio UX, Expanded VM Modal, PQ Vault & Brand Theming",
    bullets: [
      "Decluttered New Bot with a horizontal Look carousel and custom AI avatars.",
      "Added Edit Bot and Delete Bot modal, expanded Cloud VM modal, PQ Vault tab, and Organization Brand Theming.",
    ],
  },
  {
    version: "0.14.0",
    date: "2026-12-08",
    kind: "feature",
    title: "Real Plugins, Gmail OAuth2 PKCE & 24/7 Routines",
    bullets: [
      "Added native Gmail OAuth2 PKCE, custom MCP server discovery, Bot tool calling, and 24/7 Routines.",
    ],
  },
  {
    version: "0.13.2",
    date: "2026-12-08",
    kind: "fix",
    title: "Mandatory Sign-In Gate & Callback Polish",
    bullets: [
      "Enforced mandatory Sign-In gate on missing or expired sessions and polished callback screen.",
    ],
  },
  {
    version: "0.13.1",
    date: "2026-12-08",
    kind: "fix",
    title: "Session Auth, Model Reconciliation & VM Cleanup",
    bullets: [
      "Prioritized live session authentication, cross-org model reconciliation, and full VM cleanup on Bot delete.",
    ],
  },
];

export function parseSemver(version: string): [number, number, number] | null {
  const clean = version.trim().replace(/^v/i, "").split(/[-+]/)[0] ?? "";
  const parts = clean.split(".");
  if (parts.length !== 3) return null;
  const nums = parts.map((p) => (/^\d+$/.test(p) ? Number(p) : Number.NaN));
  if (nums.some((n) => Number.isNaN(n))) return null;
  return [nums[0], nums[1], nums[2]];
}

export function normalizeVersionStr(version: string): string {
  return version.trim().replace(/^v/i, "");
}

/**
 * Returns true ONLY for Minor (`x.Y.0`) and Major (`X.0.0`) feature releases (`patch === 0`).
 * Patch hotfixes (`x.y.Z` where `Z > 0`) ALWAYS return false.
 */
export function isFeatureRelease(version: string): boolean {
  const parsed = parseSemver(version);
  return parsed !== null && parsed[2] === 0;
}

/**
 * Pure gate deciding whether to present the compact "What's New" Feature Spotlight modal.
 * Never triggers when logged out, never triggers on patch hotfixes, and never repeats once seen.
 */
export function shouldShowFeatureModal(
  currentVersion: string,
  lastSeenVersion: string | null | undefined,
  isLoggedIn: boolean,
  hasSpotlight: boolean
): boolean {
  if (!isLoggedIn || !hasSpotlight || !isFeatureRelease(currentVersion)) {
    return false;
  }
  const currentNorm = normalizeVersionStr(currentVersion);
  const seenNorm = lastSeenVersion ? normalizeVersionStr(lastSeenVersion) : null;
  return seenNorm !== currentNorm;
}

/**
 * Returns the curated FeatureSpotlight for `version` ONLY when `version` is a Minor/Major release.
 * Patch hotfixes (`x.y.Z` where `Z > 0`) strictly return `null`.
 */
export function activeSpotlightFor(version: string): FeatureSpotlight | null {
  if (!isFeatureRelease(version)) return null;
  const norm = normalizeVersionStr(version);
  return FEATURE_SPOTLIGHTS.find((s) => s.version === norm) ?? null;
}
