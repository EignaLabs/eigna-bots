export type CanonicalPluginBrand =
  | "github"
  | "slack"
  | "linear"
  | "notion"
  | "jira"
  | "hubspot"
  | "stripe"
  | "google-drive"
  | "gmail"
  | "figma"
  | "discord"
  | "postgres"
  | "eigna";

export function canonicalPluginBrand(slugOrName: string): CanonicalPluginBrand | null {
  const clean = slugOrName.trim().toLowerCase().replace(/[_\s]+/g, "-");
  switch (clean) {
    case "github":
    case "github-issues":
      return "github";
    case "slack":
      return "slack";
    case "linear":
      return "linear";
    case "notion":
      return "notion";
    case "jira":
    case "atlassian-jira":
      return "jira";
    case "hubspot":
      return "hubspot";
    case "stripe":
      return "stripe";
    case "google-drive":
    case "googledrive":
    case "gdrive":
      return "google-drive";
    case "gmail":
    case "google-mail":
      return "gmail";
    case "figma":
      return "figma";
    case "discord":
      return "discord";
    case "postgres":
    case "postgresql":
    case "pg":
      return "postgres";
    case "eigna":
    case "markets":
    case "markets-mcp":
    case "eigna-markets":
      return "eigna";
    default:
      return null;
  }
}

export function fallbackMonogram(name: string): string {
  const words = name
    .trim()
    .split(/[^a-zA-Z0-9]+/)
    .filter(Boolean);
  if (words.length === 0) return "PL";
  if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
  return `${words[0][0]}${words[1][0]}`.toUpperCase();
}
