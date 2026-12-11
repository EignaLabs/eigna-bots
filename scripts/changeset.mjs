#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const DEFAULT_ROOT = path.resolve(__dirname, "..");

const BUMP_RANK = { patch: 1, minor: 2, major: 3 };
const PACKAGE_NAME = "eigna-bots";

const PATHS = {
  changesetDir: ".changeset",
  cargoToml: "desktop-gpui/Cargo.toml",
  iosProject: "mobile-ios/project.yml",
  androidGradle: "mobile-android/app/build.gradle.kts",
  changelog: "CHANGELOG.md",
};

export function parseChangesetFile(content, filename = "<memory>") {
  const normalized = content.replace(/\r\n/g, "\n");
  const match = normalized.match(/^---\n([\s\S]*?)\n---\n?([\s\S]*)$/);
  if (!match) {
    throw new Error(`Invalid changeset frontmatter in ${filename}`);
  }
  const [, frontmatter, body] = match;
  let packageName = null;
  let bump = null;
  for (const rawLine of frontmatter.split("\n")) {
    const line = rawLine.trim();
    if (!line || line.startsWith("#")) continue;
    const entry = line.match(/^["']?([^"':]+)["']?\s*:\s*(patch|minor|major)\s*$/);
    if (!entry) {
      throw new Error(`Invalid changeset frontmatter line in ${filename}: ${line}`);
    }
    packageName = entry[1].trim();
    bump = entry[2];
  }
  if (!packageName || !bump) {
    throw new Error(`Missing package bump entry in ${filename}`);
  }
  const summary = body.trim();
  if (!summary) {
    throw new Error(`Missing changeset summary in ${filename}`);
  }
  return { filename, packageName, bump, summary };
}

export function highestBump(bumps) {
  let winner = null;
  for (const bump of bumps) {
    if (!(bump in BUMP_RANK)) {
      throw new Error(`Unsupported bump level: ${bump}`);
    }
    if (!winner || BUMP_RANK[bump] > BUMP_RANK[winner]) {
      winner = bump;
    }
  }
  return winner;
}

export function bumpSemver(version, bump) {
  const match = String(version).trim().match(/^(\d+)\.(\d+)\.(\d+)$/);
  if (!match) {
    throw new Error(`Invalid SemVer version: ${version}`);
  }
  const major = Number(match[1]);
  const minor = Number(match[2]);
  const patch = Number(match[3]);
  if (bump === "major") return `${major + 1}.0.0`;
  if (bump === "minor") return `${major}.${minor + 1}.0`;
  if (bump === "patch") return `${major}.${minor}.${patch + 1}`;
  throw new Error(`Unsupported bump level: ${bump}`);
}

export function slugify(input) {
  const slug = String(input)
    .toLowerCase()
    .replace(/\.md$/i, "")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 48)
    .replace(/-+$/g, "");
  return slug || "change";
}

function replaceCargoPackageVersion(content, nextVersion) {
  const pkgSection = content.match(/(\[package\][\s\S]*?)(?=\n\[|\s*$)/);
  if (!pkgSection) {
    throw new Error(`Missing [package] section in ${PATHS.cargoToml}`);
  }
  const versionLineRe = /(^version\s*=\s*")(\d+\.\d+\.\d+)(")/m;
  const versionMatch = pkgSection[1].match(versionLineRe);
  if (!versionMatch) {
    throw new Error(`Missing package version in ${PATHS.cargoToml}`);
  }
  const currentVersion = versionMatch[2];
  if (!nextVersion) return { currentVersion, updated: content };
  const updatedSection = pkgSection[1].replace(versionLineRe, `$1${nextVersion}$3`);
  const updated = content.replace(pkgSection[1], updatedSection);
  return { currentVersion, updated };
}

export function readCurrentVersions(rootDir = DEFAULT_ROOT) {
  const cargoRaw = fs.readFileSync(path.join(rootDir, PATHS.cargoToml), "utf8");
  const { currentVersion } = replaceCargoPackageVersion(cargoRaw, null);

  const iosRaw = fs.readFileSync(path.join(rootDir, PATHS.iosProject), "utf8");
  const iosVerMatch = iosRaw.match(/MARKETING_VERSION:\s*"(\d+\.\d+\.\d+)"/);
  const iosBuildMatch = iosRaw.match(/CURRENT_PROJECT_VERSION:\s*"(\d+)"/);
  if (!iosVerMatch || !iosBuildMatch) {
    throw new Error(`Missing MARKETING_VERSION or CURRENT_PROJECT_VERSION in ${PATHS.iosProject}`);
  }

  const androidRaw = fs.readFileSync(path.join(rootDir, PATHS.androidGradle), "utf8");
  const androidVerMatch = androidRaw.match(/versionName\s*=\s*"(\d+\.\d+\.\d+)"/);
  const androidBuildMatch = androidRaw.match(/versionCode\s*=\s*(\d+)/);
  if (!androidVerMatch || !androidBuildMatch) {
    throw new Error(`Missing versionName or versionCode in ${PATHS.androidGradle}`);
  }

  const iosBuild = Number(iosBuildMatch[1]);
  const androidBuild = Number(androidBuildMatch[1]);
  return {
    version: currentVersion,
    iosVersion: iosVerMatch[1],
    iosBuild,
    androidVersion: androidVerMatch[1],
    androidBuild,
    buildNumber: Math.max(iosBuild, androidBuild),
  };
}

export function listPendingChangesets(rootDir = DEFAULT_ROOT) {
  const dir = path.join(rootDir, PATHS.changesetDir);
  if (!fs.existsSync(dir)) return [];
  const files = fs
    .readdirSync(dir)
    .filter((name) => name.endsWith(".md") && name.toLowerCase() !== "readme.md")
    .sort();
  return files.map((filename) => {
    const raw = fs.readFileSync(path.join(dir, filename), "utf8");
    return parseChangesetFile(raw, filename);
  });
}

export function addChangeset({ rootDir = DEFAULT_ROOT, bump, summary, slug }) {
  if (!(bump in BUMP_RANK)) {
    throw new Error(`--bump must be one of: patch, minor, major (got "${bump ?? ""}")`);
  }
  const cleanSummary = String(summary ?? "").trim();
  if (!cleanSummary) {
    throw new Error("--summary is required and cannot be empty");
  }
  const dir = path.join(rootDir, PATHS.changesetDir);
  fs.mkdirSync(dir, { recursive: true });

  const baseSlug = slugify(slug || cleanSummary.split(/\s+/).slice(0, 6).join(" "));
  let finalSlug = baseSlug;
  let counter = 2;
  while (fs.existsSync(path.join(dir, `${finalSlug}.md`))) {
    finalSlug = `${baseSlug}-${counter}`;
    counter += 1;
  }

  const filePath = path.join(dir, `${finalSlug}.md`);
  const content = `---\n"${PACKAGE_NAME}": ${bump}\n---\n\n${cleanSummary}\n`;
  fs.writeFileSync(filePath, content, "utf8");
  return { filePath, filename: `${finalSlug}.md`, slug: finalSlug, bump, summary: cleanSummary };
}

export function getStatus({ rootDir = DEFAULT_ROOT } = {}) {
  const current = readCurrentVersions(rootDir);
  const pending = listPendingChangesets(rootDir);
  const bump = highestBump(pending.map((item) => item.bump));
  const nextVersion = bump ? bumpSemver(current.version, bump) : null;
  const nextBuildNumber = bump ? current.buildNumber + 1 : null;
  const spotlightRequired = bump === "minor" || bump === "major";
  return {
    currentVersion: current.version,
    currentBuildNumber: current.buildNumber,
    pending,
    bump,
    nextVersion,
    nextBuildNumber,
    spotlightRequired,
  };
}

function formatChangelogSection(version, dateStr, pending) {
  const bullets = pending.map((item) => {
    const lines = item.summary
      .split("\n")
      .map((line) => line.trim())
      .filter(Boolean);
    const first = lines[0].replace(/^[-*]\s+/, "");
    const rest = lines.slice(1).map((line) => `  ${line}`);
    return [`- ${first}`, ...rest].join("\n");
  });
  return `## [${version}] - ${dateStr}\n\n${bullets.join("\n")}\n`;
}

function prependChangelog(existingContent, section) {
  const normalized = existingContent.replace(/\r\n/g, "\n");
  const firstHeadingIdx = normalized.search(/^##\s+/m);
  if (firstHeadingIdx >= 0) {
    const before = normalized.slice(0, firstHeadingIdx).trimEnd();
    const after = normalized.slice(firstHeadingIdx);
    return `${before}\n\n${section}\n${after}`;
  }
  const trimmed = normalized.trimEnd();
  if (!trimmed) return `${section}`;
  return `${trimmed}\n\n${section}`;
}

export function applyVersion({ rootDir = DEFAULT_ROOT, dryRun = false, date } = {}) {
  const status = getStatus({ rootDir });
  if (status.pending.length === 0) {
    return { ...status, changed: false, dryRun, consumedFiles: [], reminder: null };
  }

  const dateStr = date || new Date().toISOString().slice(0, 10);
  const { nextVersion, nextBuildNumber, bump, spotlightRequired, pending } = status;

  const cargoPath = path.join(rootDir, PATHS.cargoToml);
  const iosPath = path.join(rootDir, PATHS.iosProject);
  const androidPath = path.join(rootDir, PATHS.androidGradle);
  const changelogPath = path.join(rootDir, PATHS.changelog);

  const cargoUpdated = replaceCargoPackageVersion(
    fs.readFileSync(cargoPath, "utf8"),
    nextVersion
  ).updated;

  const iosRaw = fs.readFileSync(iosPath, "utf8");
  const iosUpdated = iosRaw
    .replace(/(MARKETING_VERSION:\s*")(\d+\.\d+\.\d+)(")/, `$1${nextVersion}$3`)
    .replace(/(CURRENT_PROJECT_VERSION:\s*")(\d+)(")/, `$1${nextBuildNumber}$3`);

  const androidRaw = fs.readFileSync(androidPath, "utf8");
  const androidUpdated = androidRaw
    .replace(/(versionName\s*=\s*")(\d+\.\d+\.\d+)(")/, `$1${nextVersion}$3`)
    .replace(/(versionCode\s*=\s*)(\d+)/, `$1${nextBuildNumber}`);

  const existingChangelog = fs.existsSync(changelogPath)
    ? fs.readFileSync(changelogPath, "utf8")
    : "# Changelog\n";
  const changelogUpdated = prependChangelog(
    existingChangelog,
    formatChangelogSection(nextVersion, dateStr, pending)
  );

  const consumedFiles = pending.map((item) => item.filename);

  if (!dryRun) {
    fs.writeFileSync(cargoPath, cargoUpdated, "utf8");
    fs.writeFileSync(iosPath, iosUpdated, "utf8");
    fs.writeFileSync(androidPath, androidUpdated, "utf8");
    fs.writeFileSync(changelogPath, changelogUpdated, "utf8");
    for (const filename of consumedFiles) {
      fs.unlinkSync(path.join(rootDir, PATHS.changesetDir, filename));
    }
  }

  const reminder = spotlightRequired
    ? `REMINDER (${bump} release ${nextVersion}): Update RELEASE_CHANGELOG AND the #185 Spotlight modal in desktop-gpui/src/whats_new.rs, mobile-ios, and mobile-android.`
    : `REMINDER (patch release ${nextVersion}): Add a RELEASE_CHANGELOG entry in desktop-gpui/src/whats_new.rs. Do NOT add a #185 Spotlight modal for a patch release.`;

  return {
    ...status,
    changed: true,
    dryRun,
    date: dateStr,
    consumedFiles,
    reminder,
  };
}

function parseFlags(args) {
  const flags = {};
  for (let i = 0; i < args.length; i += 1) {
    const arg = args[i];
    if (arg === "--dry-run") {
      flags.dryRun = true;
    } else if (arg === "--bump" || arg === "--summary" || arg === "--slug") {
      const value = args[i + 1];
      if (!value || value.startsWith("--")) {
        throw new Error(`Missing value for ${arg}`);
      }
      flags[arg.slice(2)] = value;
      i += 1;
    } else {
      throw new Error(`Unknown argument: ${arg}`);
    }
  }
  return flags;
}

export function main(argv = process.argv.slice(2), rootDir = DEFAULT_ROOT) {
  const [command, ...rest] = argv;
  if (!command || command === "--help" || command === "-h") {
    console.log(
      [
        "Usage:",
        '  node scripts/changeset.mjs add --bump <patch|minor|major> --summary "..." [--slug "..."]',
        "  node scripts/changeset.mjs status",
        "  node scripts/changeset.mjs version [--dry-run]",
      ].join("\n")
    );
    return 0;
  }

  const flags = parseFlags(rest);

  if (command === "add") {
    const created = addChangeset({
      rootDir,
      bump: flags.bump,
      summary: flags.summary,
      slug: flags.slug,
    });
    console.log(`Created .changeset/${created.filename} (${created.bump})`);
    return 0;
  }

  if (command === "status") {
    const status = getStatus({ rootDir });
    console.log(`Current version: ${status.currentVersion} (mobile build ${status.currentBuildNumber})`);
    if (status.pending.length === 0) {
      console.log("Pending changesets: none");
      return 0;
    }
    console.log(`Pending changesets (${status.pending.length}):`);
    for (const item of status.pending) {
      console.log(`  - [${item.bump}] ${item.filename}: ${item.summary.split("\n")[0]}`);
    }
    console.log(`Next version: ${status.nextVersion} (${status.bump})`);
    console.log(`Next mobile build: ${status.nextBuildNumber}`);
    console.log(`#185 Spotlight modal required: ${status.spotlightRequired ? "YES" : "NO"}`);
    return 0;
  }

  if (command === "version") {
    const result = applyVersion({ rootDir, dryRun: Boolean(flags.dryRun) });
    if (!result.changed) {
      console.log("No pending changesets found. Nothing to version.");
      return 0;
    }
    const prefix = result.dryRun ? "[dry-run] Would bump" : "Bumped";
    console.log(
      `${prefix} ${result.currentVersion} -> ${result.nextVersion} (${result.bump}), mobile build ${result.currentBuildNumber} -> ${result.nextBuildNumber}`
    );
    console.log(`Consumed changesets: ${result.consumedFiles.join(", ")}`);
    console.log(result.reminder);
    return 0;
  }

  throw new Error(`Unknown command: ${command}`);
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  try {
    process.exitCode = main();
  } catch (error) {
    console.error(`changeset error: ${error.message}`);
    process.exitCode = 1;
  }
}
