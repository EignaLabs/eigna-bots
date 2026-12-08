export type AvatarId =
  | "b01"
  | "b02"
  | "b03"
  | "b04"
  | "b05"
  | "b06"
  | "b07"
  | "b08"
  | "b09"
  | "b10";

export interface AvatarMeta {
  id: AvatarId;
  name: string;
  role: string;
  outfit: string;
  accentHex: string;
}

/**
 * Roman's 10 3D machined graphite-metal Bot avatars matching shared/eigna-bot-art.json.
 */
export const AVATAR_CATALOG: readonly AvatarMeta[] = [
  {
    id: "b01",
    name: "Figure",
    role: "Lead",
    outfit: "Seven machined graphite lenses stacked in subtle glance",
    accentHex: "#8d9aa8",
  },
  {
    id: "b02",
    name: "Monolith",
    role: "Engineering",
    outfit: "Machined obsidian monolith with glowing seven-crossing visor",
    accentHex: "#5bb5d8",
  },
  {
    id: "b03",
    name: "Orbit",
    role: "Markets",
    outfit: "Machined watch-bezel gimbal ring and filaments around the Figure",
    accentHex: "#c9a86a",
  },
  {
    id: "b04",
    name: "Spindle",
    role: "Research",
    outfit: "Mirror-cut faceted graphite spindle with twin orbiting micro-lenses",
    accentHex: "#6ba88e",
  },
  {
    id: "b05",
    name: "Plate",
    role: "Builder",
    outfit: "Three offset beveled satin-ceramic and brushed-graphite plates",
    accentHex: "#9aa2ae",
  },
  {
    id: "b06",
    name: "Prism",
    role: "Strategy",
    outfit: "Brushed graphite rhombus prism suspended above a glowing crossing plane",
    accentHex: "#7c88c4",
  },
  {
    id: "b07",
    name: "Shield",
    role: "Security",
    outfit: "Five-lens graphite core encased in twin curved brushed-titanium arcs",
    accentHex: "#4d86c6",
  },
  {
    id: "b08",
    name: "Blade",
    role: "Pentesting",
    outfit: "Twin matte-carbon faceted wedges split by a vertical crimson crossing",
    accentHex: "#c45b5b",
  },
  {
    id: "b09",
    name: "Halo",
    role: "Medicine",
    outfit: "Satin clinical white-ceramic three-lens core inside a dark graphite ring",
    accentHex: "#cfd6df",
  },
  {
    id: "b10",
    name: "Twin",
    role: "Support",
    outfit: "Two mirrored graphite lenses linked by a warm champagne-sand light arc",
    accentHex: "#b8a384",
  },
] as const;

const VALID_IDS = new Set<string>(AVATAR_CATALOG.map((item) => item.id));

export function resolveAvatarId(raw?: string | null): AvatarId {
  const clean = (raw ?? "").trim().toLowerCase();
  if (VALID_IDS.has(clean)) {
    return clean as AvatarId;
  }
  return "b01";
}

export function avatarMetaFor(raw?: string | null): AvatarMeta {
  const id = resolveAvatarId(raw);
  return AVATAR_CATALOG.find((item) => item.id === id) ?? AVATAR_CATALOG[0];
}
