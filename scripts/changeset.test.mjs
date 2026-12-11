import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { describe, it } from "node:test";
import {
  addChangeset,
  applyVersion,
  bumpSemver,
  getStatus,
  highestBump,
  parseChangesetFile,
} from "./changeset.mjs";

function createFixtureRepo({ version = "0.21.2", build = 29 } = {}) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "eigna-changeset-test-"));
  fs.mkdirSync(path.join(dir, ".changeset"), { recursive: true });
  fs.mkdirSync(path.join(dir, "desktop-gpui"), { recursive: true });
  fs.mkdirSync(path.join(dir, "mobile-ios"), { recursive: true });
  fs.mkdirSync(path.join(dir, "mobile-android/app"), { recursive: true });

  fs.writeFileSync(
    path.join(dir, ".changeset/config.json"),
    JSON.stringify({ baseBranch: "main", access: "restricted" }, null, 2) + "\n",
    "utf8"
  );
  fs.writeFileSync(path.join(dir, ".changeset/README.md"), "# Changesets\n", "utf8");

  fs.writeFileSync(
    path.join(dir, "desktop-gpui/Cargo.toml"),
    [
      "[package]",
      'name = "eigna-bots-desktop"',
      `version = "${version}"`,
      'edition = "2021"',
      "",
      "[dependencies]",
      'gpui = { version = "0.2.2" }',
      "",
    ].join("\n"),
    "utf8"
  );

  fs.writeFileSync(
    path.join(dir, "mobile-ios/project.yml"),
    [
      "targets:",
      "  EignaBots:",
      "    settings:",
      "      base:",
      `        MARKETING_VERSION: "${version}"`,
      `        CURRENT_PROJECT_VERSION: "${build}"`,
      "",
    ].join("\n"),
    "utf8"
  );

  fs.writeFileSync(
    path.join(dir, "mobile-android/app/build.gradle.kts"),
    [
      "android {",
      "    defaultConfig {",
      `        versionCode = ${build}`,
      `        versionName = "${version}"`,
      "    }",
      "}",
      "",
    ].join("\n"),
    "utf8"
  );

  fs.writeFileSync(
    path.join(dir, "CHANGELOG.md"),
    [
      "# Changelog",
      "",
      "Newest first.",
      "",
      `## Eigna Bots v${version} (2026-12-10)`,
      "",
      "- Previous release item.",
      "",
    ].join("\n"),
    "utf8"
  );

  return dir;
}

describe("Changesets CLI & SemVer lockstep automation", () => {
  it("parses single changeset frontmatter and computes major > minor > patch precedence", () => {
    const parsed = parseChangesetFile(
      '---\n"eigna-bots": minor\n---\n\nAdd native voice cloning controls.\n',
      "voice-cloning.md"
    );
    assert.deepEqual(parsed, {
      filename: "voice-cloning.md",
      packageName: "eigna-bots",
      bump: "minor",
      summary: "Add native voice cloning controls.",
    });

    assert.equal(highestBump(["patch"]), "patch");
    assert.equal(highestBump(["patch", "minor"]), "minor");
    assert.equal(highestBump(["patch", "major", "minor"]), "major");
    assert.equal(highestBump([]), null);

    assert.equal(bumpSemver("0.21.2", "patch"), "0.21.3");
    assert.equal(bumpSemver("0.21.2", "minor"), "0.22.0");
    assert.equal(bumpSemver("0.21.2", "major"), "1.0.0");

    assert.throws(() => parseChangesetFile("no frontmatter", "bad.md"));
    assert.throws(() => parseChangesetFile('---\n"eigna-bots": invalid\n---\n\nHi\n', "bad.md"));
  });

  it("add creates a valid standard Changesets frontmatter file", () => {
    const rootDir = createFixtureRepo();
    try {
      const created = addChangeset({
        rootDir,
        bump: "patch",
        summary: "Fix OAuth callback redirect on iOS.",
        slug: "fix-ios-oauth",
      });
      assert.equal(created.filename, "fix-ios-oauth.md");
      const raw = fs.readFileSync(created.filePath, "utf8");
      assert.equal(raw, '---\n"eigna-bots": patch\n---\n\nFix OAuth callback redirect on iOS.\n');
      const parsed = parseChangesetFile(raw, created.filename);
      assert.equal(parsed.bump, "patch");
      assert.equal(parsed.summary, "Fix OAuth callback redirect on iOS.");
    } finally {
      fs.rmSync(rootDir, { recursive: true, force: true });
    }
  });

  it("status reports spotlightRequired false for patch and true for minor and major", () => {
    const rootDir = createFixtureRepo({ version: "0.21.2", build: 29 });
    try {
      assert.equal(getStatus({ rootDir }).pending.length, 0);
      assert.equal(getStatus({ rootDir }).spotlightRequired, false);

      addChangeset({ rootDir, bump: "patch", summary: "Fix sidebar menu alignment.", slug: "fix-sidebar" });
      const patchStatus = getStatus({ rootDir });
      assert.equal(patchStatus.bump, "patch");
      assert.equal(patchStatus.nextVersion, "0.21.3");
      assert.equal(patchStatus.nextBuildNumber, 30);
      assert.equal(patchStatus.spotlightRequired, false);

      addChangeset({ rootDir, bump: "minor", summary: "Add live candlestick forecast cones.", slug: "add-candles" });
      const minorStatus = getStatus({ rootDir });
      assert.equal(minorStatus.bump, "minor");
      assert.equal(minorStatus.nextVersion, "0.22.0");
      assert.equal(minorStatus.nextBuildNumber, 30);
      assert.equal(minorStatus.spotlightRequired, true);

      addChangeset({ rootDir, bump: "major", summary: "Launch Eigna Bots 1.0 architecture.", slug: "launch-v1" });
      const majorStatus = getStatus({ rootDir });
      assert.equal(majorStatus.bump, "major");
      assert.equal(majorStatus.nextVersion, "1.0.0");
      assert.equal(majorStatus.spotlightRequired, true);
    } finally {
      fs.rmSync(rootDir, { recursive: true, force: true });
    }
  });

  it("version --dry-run makes zero file edits and preserves pending changesets", () => {
    const rootDir = createFixtureRepo({ version: "0.21.2", build: 29 });
    try {
      addChangeset({ rootDir, bump: "patch", summary: "Polish tray icon tooltip.", slug: "tray-tooltip" });

      const beforeCargo = fs.readFileSync(path.join(rootDir, "desktop-gpui/Cargo.toml"), "utf8");
      const beforeIos = fs.readFileSync(path.join(rootDir, "mobile-ios/project.yml"), "utf8");
      const beforeAndroid = fs.readFileSync(path.join(rootDir, "mobile-android/app/build.gradle.kts"), "utf8");
      const beforeChangelog = fs.readFileSync(path.join(rootDir, "CHANGELOG.md"), "utf8");

      const result = applyVersion({ rootDir, dryRun: true, date: "2026-12-11" });
      assert.equal(result.changed, true);
      assert.equal(result.dryRun, true);
      assert.equal(result.nextVersion, "0.21.3");
      assert.equal(result.nextBuildNumber, 30);
      assert.match(result.reminder, /Do NOT add a #185 Spotlight modal/);

      assert.equal(fs.readFileSync(path.join(rootDir, "desktop-gpui/Cargo.toml"), "utf8"), beforeCargo);
      assert.equal(fs.readFileSync(path.join(rootDir, "mobile-ios/project.yml"), "utf8"), beforeIos);
      assert.equal(fs.readFileSync(path.join(rootDir, "mobile-android/app/build.gradle.kts"), "utf8"), beforeAndroid);
      assert.equal(fs.readFileSync(path.join(rootDir, "CHANGELOG.md"), "utf8"), beforeChangelog);
      assert.ok(fs.existsSync(path.join(rootDir, ".changeset/tray-tooltip.md")));
    } finally {
      fs.rmSync(rootDir, { recursive: true, force: true });
    }
  });

  it("version atomically updates Cargo.toml, project.yml, build.gradle.kts, CHANGELOG.md and deletes consumed changesets", () => {
    const rootDir = createFixtureRepo({ version: "0.21.2", build: 29 });
    try {
      addChangeset({ rootDir, bump: "patch", summary: "Fix keyboard focus after modal close.", slug: "a-fix-focus" });
      addChangeset({ rootDir, bump: "minor", summary: "Add Duplex Voice push-to-talk shortcut.", slug: "b-voice-ptt" });

      const result = applyVersion({ rootDir, dryRun: false, date: "2026-12-11" });
      assert.equal(result.changed, true);
      assert.equal(result.bump, "minor");
      assert.equal(result.nextVersion, "0.22.0");
      assert.equal(result.nextBuildNumber, 30);
      assert.equal(result.spotlightRequired, true);
      assert.deepEqual(result.consumedFiles, ["a-fix-focus.md", "b-voice-ptt.md"]);
      assert.match(result.reminder, /#185 Spotlight modal/);

      const cargo = fs.readFileSync(path.join(rootDir, "desktop-gpui/Cargo.toml"), "utf8");
      assert.match(cargo, /^version = "0\.22\.0"$/m);
      assert.match(cargo, /gpui = \{ version = "0\.2\.2" \}/);

      const ios = fs.readFileSync(path.join(rootDir, "mobile-ios/project.yml"), "utf8");
      assert.match(ios, /MARKETING_VERSION: "0\.22\.0"/);
      assert.match(ios, /CURRENT_PROJECT_VERSION: "30"/);

      const android = fs.readFileSync(path.join(rootDir, "mobile-android/app/build.gradle.kts"), "utf8");
      assert.match(android, /versionName = "0\.22\.0"/);
      assert.match(android, /versionCode = 30/);

      const changelog = fs.readFileSync(path.join(rootDir, "CHANGELOG.md"), "utf8");
      const newHeaderIdx = changelog.indexOf("## [0.22.0] - 2026-12-11");
      const oldHeaderIdx = changelog.indexOf("## Eigna Bots v0.21.2 (2026-12-10)");
      assert.ok(newHeaderIdx > 0, "Expected new version header in CHANGELOG.md");
      assert.ok(newHeaderIdx < oldHeaderIdx, "Expected new version prepended before previous release");
      assert.ok(changelog.includes("- Fix keyboard focus after modal close."));
      assert.ok(changelog.includes("- Add Duplex Voice push-to-talk shortcut."));

      const remaining = fs.readdirSync(path.join(rootDir, ".changeset")).sort();
      assert.deepEqual(remaining, ["README.md", "config.json"]);

      const secondRun = applyVersion({ rootDir });
      assert.equal(secondRun.changed, false);
    } finally {
      fs.rmSync(rootDir, { recursive: true, force: true });
    }
  });
});
