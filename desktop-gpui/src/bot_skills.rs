//! Per-Bot `skills/`, `commands/`, and `memory/` workspace directories plus host/harness
//! skill and slash-command discovery for both local coding harnesses and Eigna model turns.

use crate::engines::EngineKind;
use crate::storage::{bot_workspace_dir, home_dir};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotCapabilityDirs {
    pub workspace_dir: PathBuf,
    pub skills_dir: PathBuf,
    pub commands_dir: PathBuf,
    pub memory_dir: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityKind {
    Skill,
    Command,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CapabilityScope {
    BotOwned,
    HarnessBuiltin(EngineKind),
    HostInstalled(String),
}

impl CapabilityScope {
    pub fn badge_label(&self) -> &'static str {
        match self {
            Self::BotOwned => "Bot",
            Self::HarnessBuiltin(kind) => match kind {
                EngineKind::Antigravity => "AGY",
                EngineKind::ClaudeCode => "Claude",
                EngineKind::Codex => "Codex",
                EngineKind::Cursor => "Cursor",
                EngineKind::OpenCode => "OpenCode",
                _ => "Harness",
            },
            Self::HostInstalled(_) => "Host",
        }
    }

    pub fn is_bot_owned(&self) -> bool {
        matches!(self, Self::BotOwned)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredCapability {
    pub slug: String,
    pub slash_trigger: String,
    pub title: String,
    pub description: String,
    pub kind: CapabilityKind,
    pub scope: CapabilityScope,
    pub source_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BotCapabilitySnapshot {
    pub bot_skills: Vec<DiscoveredCapability>,
    pub bot_commands: Vec<DiscoveredCapability>,
    pub harness_commands: Vec<DiscoveredCapability>,
    pub host_capabilities: Vec<DiscoveredCapability>,
}

impl BotCapabilitySnapshot {
    pub fn bot_owned_count(&self) -> usize {
        self.bot_skills.len() + self.bot_commands.len()
    }

    pub fn inherited_count(&self) -> usize {
        self.harness_commands.len() + self.host_capabilities.len()
    }

    pub fn all_capabilities(&self) -> Vec<&DiscoveredCapability> {
        let mut out = Vec::with_capacity(
            self.bot_commands.len()
                + self.bot_skills.len()
                + self.harness_commands.len()
                + self.host_capabilities.len(),
        );
        out.extend(self.bot_commands.iter());
        out.extend(self.bot_skills.iter());
        out.extend(self.harness_commands.iter());
        out.extend(self.host_capabilities.iter());
        out
    }
}

/// Ensures `<bot_workspace>/{skills,commands,memory}/` directories exist on disk.
pub fn ensure_bot_capability_dirs(workspace_dir: &Path) -> Result<BotCapabilityDirs, String> {
    let skills_dir = workspace_dir.join("skills");
    let commands_dir = workspace_dir.join("commands");
    let memory_dir = workspace_dir.join("memory");
    for dir in [workspace_dir, &skills_dir, &commands_dir, &memory_dir] {
        fs::create_dir_all(dir)
            .map_err(|e| format!("Failed creating Bot directory {}: {e}", dir.display()))?;
    }
    Ok(BotCapabilityDirs {
        workspace_dir: workspace_dir.to_path_buf(),
        skills_dir,
        commands_dir,
        memory_dir,
    })
}

/// Ensures per-Bot capability directories inside the standard workspace for `bot_id`.
pub fn ensure_bot_capability_dirs_for_bot(bot_id: &str) -> Result<BotCapabilityDirs, String> {
    let ws = bot_workspace_dir(bot_id)?;
    ensure_bot_capability_dirs(&ws)
}

/// Sanitizes a skill/command slug (`a-z0-9-_`, non-empty, no path traversal).
pub fn sanitize_capability_slug(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_start_matches('/');
    if trimmed.is_empty() {
        return Err("Enter a name (for example deploy-check or daily-brief).".into());
    }
    if trimmed.contains("..") || trimmed.contains('/') || trimmed.contains('\\') {
        return Err("Name cannot contain path separators or '..'.".into());
    }
    let mut slug = String::new();
    let mut prev_sep = true;
    for ch in trimmed.chars() {
        if slug.len() >= 48 {
            break;
        }
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_sep = false;
        } else if (ch == '-' || ch == '_' || ch.is_whitespace()) && !prev_sep {
            slug.push('-');
            prev_sep = true;
        }
    }
    let clean = slug.trim_matches('-').to_string();
    if clean.is_empty() {
        return Err("Name must contain letters or digits.".into());
    }
    Ok(clean)
}

/// Creates a Bot-owned skill at `<workspace>/skills/<slug>/SKILL.md`.
pub fn create_bot_skill(
    workspace_dir: &Path,
    raw_name: &str,
    description: &str,
    instructions: &str,
) -> Result<PathBuf, String> {
    let dirs = ensure_bot_capability_dirs(workspace_dir)?;
    let slug = sanitize_capability_slug(raw_name)?;
    let skill_dir = dirs.skills_dir.join(&slug);
    fs::create_dir_all(&skill_dir).map_err(|e| format!("Failed creating skill directory: {e}"))?;
    let desc = description.trim();
    let clean_desc = if desc.is_empty() {
        format!("Custom Bot skill for {slug}")
    } else {
        desc.replace('\n', " ")
    };
    let body = instructions.trim();
    let clean_body = if body.is_empty() {
        format!("Follow the {slug} workflow carefully and report concise results.")
    } else {
        body.to_string()
    };
    let skill_path = skill_dir.join("SKILL.md");
    let content =
        format!("---\nname: {slug}\ndescription: {clean_desc}\n---\n\n# {slug}\n\n{clean_body}\n");
    fs::write(&skill_path, content).map_err(|e| format!("Failed writing SKILL.md: {e}"))?;
    Ok(skill_path)
}

/// Creates a Bot-owned slash command at `<workspace>/commands/<slug>.md`.
pub fn create_bot_command(
    workspace_dir: &Path,
    raw_name: &str,
    description: &str,
    body: &str,
) -> Result<PathBuf, String> {
    let dirs = ensure_bot_capability_dirs(workspace_dir)?;
    let slug = sanitize_capability_slug(raw_name)?;
    let desc = description.trim();
    let clean_desc = if desc.is_empty() {
        format!("Custom Bot slash command /{slug}")
    } else {
        desc.replace('\n', " ")
    };
    let clean_body = if body.trim().is_empty() {
        format!("Execute /{slug} for the current workspace task.")
    } else {
        body.trim().to_string()
    };
    let cmd_path = dirs.commands_dir.join(format!("{slug}.md"));
    let content =
        format!("---\nname: {slug}\ndescription: {clean_desc}\n---\n\n# /{slug}\n\n{clean_body}\n");
    fs::write(&cmd_path, content).map_err(|e| format!("Failed writing command file: {e}"))?;
    Ok(cmd_path)
}

/// Extracts `(name, description)` from optional YAML frontmatter or first heading/line of a Markdown/script file.
fn parse_markdown_frontmatter(path: &Path, fallback_slug: &str) -> (String, String) {
    let Ok(raw) = fs::read_to_string(path) else {
        return (fallback_slug.to_string(), String::new());
    };
    let mut name: Option<String> = None;
    let mut description: Option<String> = None;

    let mut lines = raw.lines();
    if lines.next().map(str::trim) == Some("---") {
        for line in lines.by_ref() {
            let t = line.trim();
            if t == "---" {
                break;
            }
            if let Some(rest) = t.strip_prefix("name:") {
                let v = rest.trim().trim_matches('"').trim_matches('\'');
                if !v.is_empty() {
                    name = Some(v.to_string());
                }
            } else if let Some(rest) = t.strip_prefix("description:") {
                let v = rest.trim().trim_matches('"').trim_matches('\'');
                if !v.is_empty() {
                    description = Some(v.to_string());
                }
            }
        }
    }

    if description.is_none() {
        for line in raw.lines() {
            let t = line.trim();
            if t.is_empty() || t == "---" || t.starts_with("name:") || t.starts_with("description:")
            {
                continue;
            }
            if let Some(heading) = t.strip_prefix("# ") {
                let h = heading.trim();
                if name.is_none() && !h.is_empty() {
                    name = Some(h.trim_start_matches('/').to_string());
                }
                continue;
            }
            if !t.starts_with('#') && !t.starts_with("```") {
                description = Some(t.chars().take(120).collect());
                break;
            }
        }
    }

    let final_title = name.unwrap_or_else(|| fallback_slug.to_string());
    let final_desc = description
        .unwrap_or_default()
        .chars()
        .take(120)
        .collect::<String>();
    (final_title, final_desc)
}

fn scan_skills_directory(
    dir: &Path,
    scope: CapabilityScope,
    seen_triggers: &mut HashSet<String>,
) -> Vec<DiscoveredCapability> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();

    let mut out = Vec::new();
    for subdir in dirs {
        let skill_md = subdir.join("SKILL.md");
        if !skill_md.is_file() {
            continue;
        }
        let Some(folder_name) = subdir.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let slug =
            sanitize_capability_slug(folder_name).unwrap_or_else(|_| folder_name.to_lowercase());
        let trigger = format!("/{slug}");
        if !seen_triggers.insert(trigger.clone()) {
            continue;
        }
        let (title, description) = parse_markdown_frontmatter(&skill_md, &slug);
        out.push(DiscoveredCapability {
            slug,
            slash_trigger: trigger,
            title,
            description,
            kind: CapabilityKind::Skill,
            scope: scope.clone(),
            source_path: Some(skill_md),
        });
    }
    out
}

fn scan_commands_directory(
    dir: &Path,
    scope: CapabilityScope,
    seen_triggers: &mut HashSet<String>,
) -> Vec<DiscoveredCapability> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && matches!(
                    p.extension()
                        .and_then(|e| e.to_str())
                        .map(|e| e.to_ascii_lowercase())
                        .as_deref(),
                    Some("md" | "sh")
                )
        })
        .collect();
    files.sort();

    let mut out = Vec::new();
    for file in files {
        let Some(stem) = file.file_stem().and_then(|n| n.to_str()) else {
            continue;
        };
        let slug = sanitize_capability_slug(stem).unwrap_or_else(|_| stem.to_lowercase());
        let trigger = format!("/{slug}");
        if !seen_triggers.insert(trigger.clone()) {
            continue;
        }
        let (title, description) = parse_markdown_frontmatter(&file, &slug);
        out.push(DiscoveredCapability {
            slug,
            slash_trigger: trigger,
            title,
            description,
            kind: CapabilityKind::Command,
            scope: scope.clone(),
            source_path: Some(file),
        });
    }
    out
}

/// Built-in slash commands exposed by local harnesses when inherited.
pub fn builtin_harness_slash_commands(kind: EngineKind) -> Vec<DiscoveredCapability> {
    let defs: &[(&str, &str)] = match kind {
        EngineKind::Antigravity => &[
            ("plan", "Create a step-by-step plan before executing"),
            ("compact", "Summarize conversation context to free space"),
            ("goal", "Run thoroughly until the goal is fully achieved"),
            (
                "schedule",
                "Set a one-shot timer or recurring cron schedule",
            ),
            (
                "grill-me",
                "Resolve design decisions through interactive Q&A",
            ),
            ("learn", "Persist a workflow lesson for future sessions"),
            (
                "boost",
                "Deep thinking, strategic planning, and verification",
            ),
            ("browser", "Search, inspect, or interact with web pages"),
        ],
        EngineKind::ClaudeCode => &[
            ("compact", "Compact conversation context"),
            ("clear", "Start a fresh session context"),
            ("plan", "Switch into structured planning mode"),
            ("review", "Review current branch changes"),
        ],
        EngineKind::Codex => &[
            ("plan", "Outline an execution plan first"),
            ("review", "Audit changes and flag regressions"),
            ("diff", "Inspect git diff in the active workspace"),
            ("compact", "Compress session history"),
        ],
        EngineKind::Cursor => &[
            ("plan", "Plan changes across files"),
            ("review", "Review workspace modifications"),
        ],
        EngineKind::OpenCode => &[
            ("compact", "Compact active session"),
            ("review", "Review pending edits"),
        ],
        _ => &[],
    };

    defs.iter()
        .map(|(slug, desc)| DiscoveredCapability {
            slug: (*slug).to_string(),
            slash_trigger: format!("/{slug}"),
            title: (*slug).to_string(),
            description: (*desc).to_string(),
            kind: CapabilityKind::Command,
            scope: CapabilityScope::HarnessBuiltin(kind),
            source_path: None,
        })
        .collect()
}

/// Pure scanner discovering Bot-owned `skills/` & `commands/` plus optional host & harness
/// skills/commands from `home_dir`.
pub fn discover_bot_capabilities_in(
    bot_workspace: &Path,
    home: &Path,
    harness_kind: Option<EngineKind>,
    inherit_host_skills: bool,
) -> BotCapabilitySnapshot {
    let mut seen_triggers = HashSet::new();

    let bot_commands = scan_commands_directory(
        &bot_workspace.join("commands"),
        CapabilityScope::BotOwned,
        &mut seen_triggers,
    );
    let bot_skills = scan_skills_directory(
        &bot_workspace.join("skills"),
        CapabilityScope::BotOwned,
        &mut seen_triggers,
    );

    let mut harness_commands = Vec::new();
    let mut host_capabilities = Vec::new();

    if inherit_host_skills {
        // Harness built-in slash commands for active harness (or AGY/Claude/Codex defaults if bound)
        let target_kinds: Vec<EngineKind> = match harness_kind {
            Some(kind)
                if matches!(
                    kind,
                    EngineKind::Antigravity
                        | EngineKind::ClaudeCode
                        | EngineKind::Codex
                        | EngineKind::Cursor
                        | EngineKind::OpenCode
                ) =>
            {
                vec![kind]
            }
            _ => vec![EngineKind::Antigravity],
        };
        for kind in target_kinds {
            for cmd in builtin_harness_slash_commands(kind) {
                if seen_triggers.insert(cmd.slash_trigger.clone()) {
                    harness_commands.push(cmd);
                }
            }
        }

        let host_skill_dirs: &[(&str, &str)] = &[
            (".agents/skills", "agents"),
            (".gemini/config/skills", "gemini"),
            (".gemini/skills", "gemini"),
            (".gemini/antigravity-cli/builtin/skills", "agy"),
            (".claude/skills", "claude"),
            (".codex/skills", "codex"),
            (".cursor/skills", "cursor"),
        ];
        for (rel, label) in host_skill_dirs {
            let dir = home.join(rel);
            if dir.is_dir() {
                host_capabilities.extend(scan_skills_directory(
                    &dir,
                    CapabilityScope::HostInstalled((*label).to_string()),
                    &mut seen_triggers,
                ));
            }
        }

        let host_command_dirs: &[(&str, &str)] =
            &[(".claude/commands", "claude"), (".codex/prompts", "codex")];
        for (rel, label) in host_command_dirs {
            let dir = home.join(rel);
            if dir.is_dir() {
                host_capabilities.extend(scan_commands_directory(
                    &dir,
                    CapabilityScope::HostInstalled((*label).to_string()),
                    &mut seen_triggers,
                ));
            }
        }
    }

    BotCapabilitySnapshot {
        bot_skills,
        bot_commands,
        harness_commands,
        host_capabilities,
    }
}

/// Convenience scanner using the active OS home directory.
pub fn discover_bot_capabilities(
    bot_workspace: &Path,
    harness_kind: Option<EngineKind>,
    inherit_host_skills: bool,
) -> BotCapabilitySnapshot {
    discover_bot_capabilities_in(
        bot_workspace,
        &home_dir(),
        harness_kind,
        inherit_host_skills,
    )
}

/// Filters discovered skills & commands when the composer starts with `/`.
/// Returns an empty list unless the composer text begins with `/` on a single token prefix.
pub fn filter_slash_capabilities(
    snapshot: &BotCapabilitySnapshot,
    composer_text: &str,
    limit: usize,
) -> Vec<DiscoveredCapability> {
    let trimmed_start = composer_text.trim_start();
    if !trimmed_start.starts_with('/') || trimmed_start.contains('\n') {
        return Vec::new();
    }
    // Only open autocomplete while typing the leading slash command token (before first space).
    if trimmed_start.contains(' ') {
        return Vec::new();
    }
    let query = trimmed_start.trim_start_matches('/').to_ascii_lowercase();

    let mut prefix_matches = Vec::new();
    let mut substr_matches = Vec::new();
    for item in snapshot.all_capabilities() {
        if query.is_empty() {
            prefix_matches.push(item.clone());
            continue;
        }
        let slug_lc = item.slug.to_ascii_lowercase();
        let title_lc = item.title.to_ascii_lowercase();
        let desc_lc = item.description.to_ascii_lowercase();
        if slug_lc.starts_with(&query) || title_lc.starts_with(&query) {
            prefix_matches.push(item.clone());
        } else if slug_lc.contains(&query) || title_lc.contains(&query) || desc_lc.contains(&query)
        {
            substr_matches.push(item.clone());
        }
    }

    prefix_matches.extend(substr_matches);
    prefix_matches.truncate(limit);
    prefix_matches
}

/// Builds a concise prompt context section describing Bot-owned skills/commands and host inheritance
/// for both Eigna model turns and local harness runs.
pub fn format_bot_capabilities_prompt_section(
    snapshot: &BotCapabilitySnapshot,
    workspace_dir: &Path,
) -> Option<String> {
    if snapshot.bot_owned_count() == 0 && snapshot.inherited_count() == 0 {
        return None;
    }
    let mut lines: Vec<String> = Vec::new();
    if snapshot.bot_owned_count() > 0 {
        let items: Vec<String> = snapshot
            .bot_commands
            .iter()
            .chain(snapshot.bot_skills.iter())
            .take(12)
            .map(|c| {
                if c.description.is_empty() {
                    c.slash_trigger.clone()
                } else {
                    format!("{} ({})", c.slash_trigger, c.description)
                }
            })
            .collect();
        lines.push(format!(
            "Bot workspace skills and commands in {}: {}.",
            workspace_dir.display(),
            items.join("; ")
        ));
    }
    if snapshot.inherited_count() > 0 {
        let inherited: Vec<String> = snapshot
            .harness_commands
            .iter()
            .chain(snapshot.host_capabilities.iter())
            .take(12)
            .map(|c| c.slash_trigger.clone())
            .collect();
        lines.push(format!(
            "Inherited host and harness capabilities available: {}.",
            inherited.join(", ")
        ));
    }
    Some(lines.join(" "))
}

/// Environment variables injected into local harness subprocesses so they can read per-Bot
/// `skills/`, `commands/`, and `memory/` alongside host capabilities.
pub fn bot_capability_env_vars(
    workspace_dir: &Path,
    inherit_host_skills: bool,
) -> Vec<(&'static str, String)> {
    vec![
        (
            "EIGNA_BOT_WORKSPACE",
            workspace_dir.to_string_lossy().to_string(),
        ),
        (
            "EIGNA_BOT_SKILLS_DIR",
            workspace_dir.join("skills").to_string_lossy().to_string(),
        ),
        (
            "EIGNA_BOT_COMMANDS_DIR",
            workspace_dir.join("commands").to_string_lossy().to_string(),
        ),
        (
            "EIGNA_BOT_MEMORY_DIR",
            workspace_dir.join("memory").to_string_lossy().to_string(),
        ),
        (
            "EIGNA_INHERIT_HOST_SKILLS",
            if inherit_host_skills { "1" } else { "0" }.to_string(),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("eigna-bot-skills-{label}-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn ensures_bot_dirs_creates_skills_and_commands_and_discovers_with_and_without_host_inheritance(
    ) {
        let root = unique_temp_dir("discover");
        let bot_ws = root.join("bot-ws");
        let fake_home = root.join("home");

        let dirs = ensure_bot_capability_dirs(&bot_ws).unwrap();
        assert!(dirs.skills_dir.is_dir());
        assert!(dirs.commands_dir.is_dir());
        assert!(dirs.memory_dir.is_dir());

        let skill_path = create_bot_skill(
            &bot_ws,
            "Deploy Check",
            "Verify release checksums before deploy",
            "Run manifest checks first.",
        )
        .unwrap();
        assert!(skill_path.is_file());

        let cmd_path = create_bot_command(
            &bot_ws,
            "ship-notes",
            "Draft concise release notes",
            "Summarize user-facing changes.",
        )
        .unwrap();
        assert!(cmd_path.is_file());

        // Host skills and commands under fake home
        let host_skill_dir = fake_home.join(".agents/skills/ponytail");
        fs::create_dir_all(&host_skill_dir).unwrap();
        fs::write(
            host_skill_dir.join("SKILL.md"),
            "---\nname: ponytail\ndescription: Minimalist senior engineering mode\n---\n",
        )
        .unwrap();

        let claude_cmds = fake_home.join(".claude/commands");
        fs::create_dir_all(&claude_cmds).unwrap();
        fs::write(
            claude_cmds.join("audit.md"),
            "# /audit\nRun a focused security audit.\n",
        )
        .unwrap();

        // Inherit ON: discovers Bot-owned + AGY built-in commands + host skills/commands
        let snap_on =
            discover_bot_capabilities_in(&bot_ws, &fake_home, Some(EngineKind::Antigravity), true);
        assert_eq!(snap_on.bot_skills.len(), 1);
        assert_eq!(snap_on.bot_skills[0].slash_trigger, "/deploy-check");
        assert_eq!(snap_on.bot_commands.len(), 1);
        assert_eq!(snap_on.bot_commands[0].slash_trigger, "/ship-notes");
        assert!(snap_on
            .harness_commands
            .iter()
            .any(|c| c.slash_trigger == "/plan" && c.scope.badge_label() == "AGY"));
        assert!(snap_on
            .host_capabilities
            .iter()
            .any(|c| c.slash_trigger == "/ponytail"));
        assert!(snap_on
            .host_capabilities
            .iter()
            .any(|c| c.slash_trigger == "/audit"));

        // Inherit OFF: strictly Bot-owned skills & commands only
        let snap_off =
            discover_bot_capabilities_in(&bot_ws, &fake_home, Some(EngineKind::Antigravity), false);
        assert_eq!(snap_off.bot_owned_count(), 2);
        assert_eq!(snap_off.inherited_count(), 0);

        // Slash autocomplete filtering
        let all_slash = filter_slash_capabilities(&snap_on, "/", 8);
        assert!(!all_slash.is_empty());
        assert_eq!(all_slash[0].slash_trigger, "/ship-notes");
        assert_eq!(all_slash[1].slash_trigger, "/deploy-check");

        let filtered = filter_slash_capabilities(&snap_on, "/pl", 8);
        assert!(!filtered.is_empty());
        assert_eq!(filtered[0].slash_trigger, "/plan");

        // Regular prose or post-space text closes autocomplete
        assert!(filter_slash_capabilities(&snap_on, "hello", 8).is_empty());
        assert!(filter_slash_capabilities(&snap_on, "/plan ship v0.16", 8).is_empty());

        // Path traversal rejected
        assert!(sanitize_capability_slug("../evil").is_err());
        assert!(sanitize_capability_slug("a/b").is_err());

        let prompt_ctx = format_bot_capabilities_prompt_section(&snap_on, &bot_ws).unwrap();
        assert!(prompt_ctx.contains("/deploy-check"));
        assert!(prompt_ctx.contains("/plan"));

        let _ = fs::remove_dir_all(&root);
    }
}
