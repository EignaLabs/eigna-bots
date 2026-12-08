/**
 * Strict SemVer "What's New" Feature Spotlight Modal gate (Minor `x.Y.0` and Major `X.0.0`
 * releases ONLY) and chronological Release Changelog catalog.
 *
 * Patch hotfixes (`x.y.Z` where `Z > 0`) MUST NEVER trigger the modal and belong exclusively
 * in the full Release Changelog viewer.
 */

export type ReleaseKind = "feature" | "fix";

export interface ReleaseChangelogEntry {
  version: string;
  date: string;
  kind: ReleaseKind;
  title: string;
  bullets: readonly string[];
}

export const RELEASE_CHANGELOG: readonly ReleaseChangelogEntry[] = [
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
