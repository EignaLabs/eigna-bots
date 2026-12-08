use crate::mcp_client::McpToolDescriptor;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Authentication mechanism used by a real Eigna Bots plugin.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum PluginAuthKind {
    OAuth2Pkce,
    ApiToken,
    McpHttp,
}

/// Static definition of a built-in native plugin with real executable tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuiltinPluginSpec {
    pub slug: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub category: &'static str,
    pub auth_kind: PluginAuthKind,
    pub tool_names: &'static [&'static str],
    pub token_placeholder: &'static str,
    pub token_hint: &'static str,
}

pub const BUILTIN_PLUGINS: [BuiltinPluginSpec; 5] = [
    BuiltinPluginSpec {
        slug: "gmail",
        name: "Gmail",
        description: "Read inbox, search threads, inspect messages, and create ready-to-send Gmail drafts.",
        category: "communication",
        auth_kind: PluginAuthKind::OAuth2Pkce,
        tool_names: &["gmail_search", "gmail_read_message", "gmail_create_draft"],
        token_placeholder: "",
        token_hint: "Optional self-hosted fallback: create a Desktop OAuth client in Google Cloud Console with Gmail API enabled.",
    },
    BuiltinPluginSpec {
        slug: "github",
        name: "GitHub",
        description: "Inspect repositories, issues, and pull requests via GitHub REST API.",
        category: "developer",
        auth_kind: PluginAuthKind::ApiToken,
        tool_names: &["github_list_issues", "github_list_prs", "github_get_issue"],
        token_placeholder: "ghp_... or github_pat_...",
        token_hint: "Use a GitHub personal access token with read access to repositories, issues, and pull requests.",
    },
    BuiltinPluginSpec {
        slug: "stripe",
        name: "Stripe",
        description: "Read customers and subscriptions via Stripe API.",
        category: "finance",
        auth_kind: PluginAuthKind::ApiToken,
        tool_names: &["stripe_list_customers", "stripe_list_subscriptions"],
        token_placeholder: "rk_live_... or sk_test_...",
        token_hint: "Use a read-only Stripe restricted key (rk_live_... or rk_test_...).",
    },
    BuiltinPluginSpec {
        slug: "slack",
        name: "Slack",
        description: "Read channels and recent messages via Slack Web API.",
        category: "communication",
        auth_kind: PluginAuthKind::ApiToken,
        tool_names: &["slack_list_channels", "slack_read_channel"],
        token_placeholder: "xoxb-...",
        token_hint: "Use a Slack Bot token with channels:read and channels:history scopes.",
    },
    BuiltinPluginSpec {
        slug: "linear",
        name: "Linear",
        description: "Query teams and issues via Linear GraphQL API.",
        category: "developer",
        auth_kind: PluginAuthKind::ApiToken,
        tool_names: &["linear_list_issues"],
        token_placeholder: "lin_api_...",
        token_hint: "Create a personal API key in Linear (Settings > API).",
    },
];

pub fn builtin_plugin_spec(slug: &str) -> Option<BuiltinPluginSpec> {
    BUILTIN_PLUGINS
        .iter()
        .copied()
        .find(|spec| spec.slug.eq_ignore_ascii_case(slug.trim()))
}

pub fn builtin_plugin_auth_kind(slug: &str) -> PluginAuthKind {
    builtin_plugin_spec(slug)
        .map(|s| s.auth_kind)
        .unwrap_or(PluginAuthKind::ApiToken)
}

/// Human-facing provider brand name used in the 1-click browser OAuth CTA & waiting copy.
pub fn oauth_provider_display(slug: &str) -> &'static str {
    match slug.trim().to_ascii_lowercase().as_str() {
        "gmail" | "google" => "Google",
        "github" => "GitHub",
        "slack" => "Slack",
        "linear" => "Linear",
        "stripe" => "Stripe",
        _ => "Provider",
    }
}

/// Primary 1-click CTA label (`Continue with Google`, `Continue with GitHub`, etc.).
pub fn oauth_provider_cta_label(slug: &str) -> String {
    format!("Continue with {}", oauth_provider_display(slug))
}

/// Builds the honest built-in plugin catalog with real tool counts and zero fake pagination.
pub fn builtin_plugin_catalog() -> PluginDirectoryState {
    let apps: Vec<DirectoryPluginApp> = BUILTIN_PLUGINS
        .iter()
        .map(|spec| DirectoryPluginApp {
            slug: spec.slug.to_string(),
            name: spec.name.to_string(),
            description: spec.description.to_string(),
            logo: None,
            categories: vec![spec.category.to_string()],
            action_count: spec.tool_names.len() as u32,
            permission_count: Some(1),
            scoped_action_count: Some(spec.tool_names.len() as u32),
            enabled: false,
        })
        .collect();
    let total = apps.len();
    PluginDirectoryState {
        apps,
        total,
        next_cursor: None,
        query: String::new(),
    }
}

/// Merges gateway-supplied org plugins into `dir` without duplicating existing slugs.
pub fn merge_gateway_plugins(
    dir: &mut PluginDirectoryState,
    gateway_apps: Vec<DirectoryPluginApp>,
) {
    let mut seen: HashSet<String> = dir
        .apps
        .iter()
        .map(|a| a.slug.to_ascii_lowercase())
        .collect();
    for app in gateway_apps {
        if seen.insert(app.slug.to_ascii_lowercase()) {
            dir.apps.push(app);
        }
    }
    dir.total = dir.apps.len();
}

fn default_true_bool() -> bool {
    true
}

/// User-configured Streamable HTTP MCP plugin persisted in `state.pqc.json` (zero secrets).
/// Optional bearer tokens live exclusively in `SecretStore::plugin_secrets` (`vault.pqc.json`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CustomMcpPlugin {
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub endpoint_url: String,
    #[serde(default = "default_true_bool")]
    pub enabled: bool,
    #[serde(default)]
    pub discovered_tools: Vec<McpToolDescriptor>,
    #[serde(default)]
    pub last_checked: Option<String>,
}

/// Produces a stable, URL-safe plugin slug prefixed with `mcp-` for a custom MCP plugin.
pub fn slugify_custom_mcp_name(name: &str) -> String {
    let mut out = String::from("mcp-");
    let mut prev_dash = true;
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.len() <= 4 {
        "mcp-custom".to_string()
    } else {
        out.chars().take(40).collect()
    }
}

/// Directory plugin entry returned by `GET /composio/apps`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryPluginApp {
    pub slug: String,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub logo: Option<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub action_count: u32,
    #[serde(default)]
    pub permission_count: Option<u32>,
    #[serde(default)]
    pub scoped_action_count: Option<u32>,
    #[serde(default)]
    pub enabled: bool,
}

/// Paged plugin directory response from `GET /composio/apps?limit=...&cursor=...`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PagedPluginsResponse {
    pub apps: Vec<DirectoryPluginApp>,
    pub total: usize,
    #[serde(default)]
    pub next_cursor: Option<String>,
}

/// Cursor-paginated plugin directory state held in `AppState`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PluginDirectoryState {
    pub apps: Vec<DirectoryPluginApp>,
    pub total: usize,
    pub next_cursor: Option<String>,
    pub query: String,
}

impl PluginDirectoryState {
    pub fn reset(&mut self, query: impl Into<String>) {
        self.apps.clear();
        self.total = 0;
        self.next_cursor = None;
        self.query = query.into();
    }

    /// Appends a fetched page, deduplicating by `slug` while preserving server display order.
    pub fn append_page(&mut self, page: PagedPluginsResponse) {
        let mut seen: HashSet<String> = self.apps.iter().map(|a| a.slug.clone()).collect();
        for app in page.apps {
            if seen.insert(app.slug.clone()) {
                self.apps.push(app);
            }
        }
        self.total = page.total;
        self.next_cursor = page.next_cursor;
    }

    pub fn has_more(&self) -> bool {
        self.next_cursor.is_some()
    }
}

pub fn parse_paged_plugins_response(raw: &str) -> Result<PagedPluginsResponse, serde_json::Error> {
    serde_json::from_str(raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOCK_PAGE_1: &str = r#"{
        "apps": [
            {
                "slug": "github",
                "name": "GitHub",
                "description": "Repositories and pull requests",
                "logo": null,
                "categories": ["developer"],
                "actionCount": 42,
                "permissionCount": 3,
                "scopedActionCount": 42,
                "enabled": true
            },
            {
                "slug": "linear",
                "name": "Linear",
                "description": "Issue tracking",
                "logo": null,
                "categories": ["productivity"],
                "actionCount": 18,
                "permissionCount": 2,
                "scopedActionCount": 18,
                "enabled": false
            }
        ],
        "total": 3,
        "nextCursor": "2"
    }"#;

    const MOCK_PAGE_2: &str = r#"{
        "apps": [
            {
                "slug": "linear",
                "name": "Linear",
                "description": "Issue tracking",
                "logo": null,
                "categories": ["productivity"],
                "actionCount": 18,
                "permissionCount": 2,
                "scopedActionCount": 18,
                "enabled": false
            },
            {
                "slug": "slack",
                "name": "Slack",
                "description": "Team messaging",
                "logo": null,
                "categories": ["communication"],
                "actionCount": 25,
                "permissionCount": 4,
                "scopedActionCount": 25,
                "enabled": false
            }
        ],
        "total": 3,
        "nextCursor": null
    }"#;

    #[test]
    fn accumulates_paged_plugins_and_deduplicates_across_cursors() {
        let mut dir = PluginDirectoryState::default();
        let page1 = parse_paged_plugins_response(MOCK_PAGE_1).unwrap();
        dir.append_page(page1);
        assert_eq!(dir.apps.len(), 2);
        assert_eq!(dir.total, 3);
        assert_eq!(dir.next_cursor.as_deref(), Some("2"));
        assert!(dir.has_more());

        let page2 = parse_paged_plugins_response(MOCK_PAGE_2).unwrap();
        dir.append_page(page2);
        assert_eq!(dir.apps.len(), 3);
        assert_eq!(
            dir.apps.iter().map(|a| a.slug.as_str()).collect::<Vec<_>>(),
            vec!["github", "linear", "slack"]
        );
        assert!(!dir.has_more());

        dir.reset("git");
        assert!(dir.apps.is_empty());
        assert_eq!(dir.query, "git");
        assert!(!dir.has_more());
    }
}
