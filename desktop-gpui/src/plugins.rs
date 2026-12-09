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

pub const BUILTIN_PLUGINS: [BuiltinPluginSpec; 19] = [
    BuiltinPluginSpec {
        slug: "google-workspace",
        name: "Google Workspace",
        description: "Unified 1-click bundle connecting Gmail, Google Calendar, Google Drive, and Google Sheets in one sign-in.",
        category: "workspace",
        auth_kind: PluginAuthKind::OAuth2Pkce,
        tool_names: &[
            "gmail_search",
            "gmail_read_message",
            "gmail_create_draft",
            "calendar_list_events",
            "calendar_freebusy",
            "calendar_create_event",
            "drive_search_files",
            "drive_list_folder",
            "drive_read_metadata",
            "sheets_read_range",
            "sheets_append_row",
            "sheets_update_range",
        ],
        token_placeholder: "",
        token_hint: "Connect Gmail, Calendar, Drive, and Sheets in one click. Calendar writes and Sheets mutations always ask in Needs you.",
    },
    BuiltinPluginSpec {
        slug: "gmail",
        name: "Gmail",
        description: "Multi-account inbox search, message reading, and ready-to-send drafts across labeled Google accounts.",
        category: "communication",
        auth_kind: PluginAuthKind::OAuth2Pkce,
        tool_names: &["gmail_search", "gmail_read_message", "gmail_create_draft"],
        token_placeholder: "",
        token_hint: "Optional self-hosted fallback: create a Desktop OAuth client in Google Cloud Console with Gmail API enabled.",
    },
    BuiltinPluginSpec {
        slug: "google-calendar",
        name: "Google Calendar",
        description: "Inspect schedules, check free/busy slots, and create events gated through Needs you approval.",
        category: "workspace",
        auth_kind: PluginAuthKind::OAuth2Pkce,
        tool_names: &[
            "calendar_list_events",
            "calendar_freebusy",
            "calendar_create_event",
        ],
        token_placeholder: "",
        token_hint: "1-click Google sign-in. Event creation is strictly held in Needs you until you approve.",
    },
    BuiltinPluginSpec {
        slug: "google-drive",
        name: "Google Drive",
        description: "Search files, list folders, and read Drive document metadata in read-only mode.",
        category: "workspace",
        auth_kind: PluginAuthKind::OAuth2Pkce,
        tool_names: &[
            "drive_search_files",
            "drive_list_folder",
            "drive_read_metadata",
        ],
        token_placeholder: "",
        token_hint: "1-click Google sign-in with read-only Drive metadata scopes.",
    },
    BuiltinPluginSpec {
        slug: "google-sheets",
        name: "Google Sheets",
        description: "Read ranges and append or update cells with write operations gated through Needs you approval.",
        category: "workspace",
        auth_kind: PluginAuthKind::OAuth2Pkce,
        tool_names: &[
            "sheets_read_range",
            "sheets_append_row",
            "sheets_update_range",
        ],
        token_placeholder: "",
        token_hint: "1-click Google sign-in. Appending rows and updating ranges always require approval in Needs you.",
    },
    BuiltinPluginSpec {
        slug: "whatsapp",
        name: "WhatsApp Business",
        description: "List approved templates and send messages via WhatsApp Cloud API (outbound sends always ask in Needs you).",
        category: "communication",
        auth_kind: PluginAuthKind::ApiToken,
        tool_names: &["whatsapp_list_templates", "whatsapp_send_message"],
        token_placeholder: "phone_number_id:EAAG... or op://vault/whatsapp/token",
        token_hint: "Enter `phone_number_id:access_token` (or `waba_id:phone_number_id:token`) or an op:// 1Password reference. Outbound messages always ask in Needs you.",
    },
    BuiltinPluginSpec {
        slug: "telegram",
        name: "Telegram",
        description: "Read updates, inspect chats, and send messages via Telegram Bot API (sends always ask in Needs you; never joins groups).",
        category: "communication",
        auth_kind: PluginAuthKind::ApiToken,
        tool_names: &[
            "telegram_get_updates",
            "telegram_get_chat",
            "telegram_send_message",
        ],
        token_placeholder: "123456:ABC-DEF... or op://vault/telegram/bot_token",
        token_hint: "Paste a BotFather token or op:// 1Password reference. Outbound sends always require Needs you approval.",
    },
    BuiltinPluginSpec {
        slug: "signal",
        name: "Signal",
        description: "Receive messages, list groups, and send replies through signal-cli-rest-api (sends always ask in Needs you).",
        category: "communication",
        auth_kind: PluginAuthKind::ApiToken,
        tool_names: &[
            "signal_receive_messages",
            "signal_list_groups",
            "signal_send_message",
        ],
        token_placeholder: "http://127.0.0.1:8080|+34600000000 or op://vault/signal/bridge",
        token_hint: "Enter `bridge_url|+number` (or `bridge_url|+number|bearer_token`) or an op:// 1Password reference.",
    },
    BuiltinPluginSpec {
        slug: "zernio",
        name: "Zernio",
        description: "List connected social accounts, inspect queue slots, and schedule posts gated through Needs you.",
        category: "social",
        auth_kind: PluginAuthKind::ApiToken,
        tool_names: &[
            "zernio_list_accounts",
            "zernio_list_queue_slots",
            "zernio_schedule_post",
        ],
        token_placeholder: "zn_live_... or op://vault/zernio/api_key",
        token_hint: "Paste your Zernio API v1 Bearer token or op:// 1Password reference. Post scheduling always asks in Needs you.",
    },
    BuiltinPluginSpec {
        slug: "x",
        name: "X",
        description: "Search recent posts, read user timelines, and publish posts gated through Needs you approval.",
        category: "social",
        auth_kind: PluginAuthKind::ApiToken,
        tool_names: &["x_search_recent", "x_get_user_tweets", "x_create_post"],
        token_placeholder: "AAAA... or op://vault/x/bearer_token",
        token_hint: "Paste your X API v2 Bearer token or op:// 1Password reference. Publishing posts always asks in Needs you.",
    },
    BuiltinPluginSpec {
        slug: "higgsfield",
        name: "Higgsfield",
        description: "List creative models, generate images, poll jobs, and generate videos gated through Needs you.",
        category: "creative",
        auth_kind: PluginAuthKind::ApiToken,
        tool_names: &[
            "higgsfield_list_models",
            "higgsfield_generate_image",
            "higgsfield_generate_video",
            "higgsfield_get_job",
        ],
        token_placeholder: "hf_key_... or op://vault/higgsfield/api_key",
        token_hint: "Paste your Higgsfield API key or op:// 1Password reference. Video generation always requires Needs you approval.",
    },
    BuiltinPluginSpec {
        slug: "figma",
        name: "Figma",
        description: "Inspect files, components, design tokens, frame exports, and review comments (posting comments asks in Needs you).",
        category: "creative",
        auth_kind: PluginAuthKind::ApiToken,
        tool_names: &[
            "figma_get_me",
            "figma_get_file",
            "figma_get_file_components",
            "figma_export_images",
            "figma_list_comments",
            "figma_post_comment",
        ],
        token_placeholder: "figd_...  OR  op://vault/figma/token  OR  desktop",
        token_hint: "Paste a Figma Personal Access Token (figd_...), an op:// reference, `desktop` for local Figma Desktop MCP (127.0.0.1:3845/mcp), or `https://mcp.figma.com/mcp|<token>`. Posting comments always asks in Needs you.",
    },
    BuiltinPluginSpec {
        slug: "blender",
        name: "Blender",
        description: "Inspect 3D scenes, objects, materials, and viewport previews, or run bpy scripts in Blender (scripts ask in Needs you).",
        category: "creative",
        auth_kind: PluginAuthKind::ApiToken,
        tool_names: &[
            "blender_get_scene_info",
            "blender_get_object_info",
            "blender_get_viewport_screenshot",
            "blender_execute_code",
        ],
        token_placeholder: "local  OR  127.0.0.1:9876  OR  http://127.0.0.1:8766/mcp",
        token_hint: "Enter `local` (default 127.0.0.1:9876 Blender MCP socket addon), `host:port`, or a Streamable HTTP Blender MCP URL. Running Blender Python scripts always asks in Needs you.",
    },
    BuiltinPluginSpec {
        slug: "onepassword",
        name: "1Password",
        description: "Browse vault and item metadata as op:// references with zero raw secret values ever returned to Bots.",
        category: "security",
        auth_kind: PluginAuthKind::ApiToken,
        tool_names: &["op_list_vaults", "op_list_items"],
        token_placeholder: "local  OR  https://connect.local:8080|<connect_token>",
        token_hint: "Enter `local` to use local 1Password CLI (`op-agent` / `op`), or `connect_url|token` for 1Password Connect Server. Raw secrets are never exposed.",
    },
    BuiltinPluginSpec {
        slug: "github",
        name: "GitHub",
        description: "Inspect repositories, issues, and pull requests via GitHub REST API.",
        category: "developer",
        auth_kind: PluginAuthKind::ApiToken,
        tool_names: &["github_list_issues", "github_list_prs", "github_get_issue"],
        token_placeholder: "ghp_... or op://vault/github/token",
        token_hint: "Use a GitHub personal access token or op:// reference with read access to repositories, issues, and pull requests.",
    },
    BuiltinPluginSpec {
        slug: "stripe",
        name: "Stripe",
        description: "Read customers and subscriptions via Stripe API.",
        category: "finance",
        auth_kind: PluginAuthKind::ApiToken,
        tool_names: &["stripe_list_customers", "stripe_list_subscriptions"],
        token_placeholder: "rk_live_... or op://vault/stripe/key",
        token_hint: "Use a read-only Stripe restricted key (rk_live_... or rk_test_...) or op:// reference.",
    },
    BuiltinPluginSpec {
        slug: "edel-markets",
        name: "Edel Markets",
        description: "Spot, Perps, Swaps / RFQ, calibrated forecasts, risk checks, and gated trade actions.",
        category: "finance",
        auth_kind: PluginAuthKind::ApiToken,
        tool_names: &["edel_forecast", "edel_risk_check", "edel_draft_order"],
        token_placeholder: "EDEL_MCP_KEY_MAINNET  OR  op://vault/edel/key",
        token_hint: "MainNet endpoint: https://mcp.edel-api.xyz/mcp (Bearer EDEL_MCP_KEY_MAINNET). Supports Vault keys and op:// references. Trade actions always ask in Needs you.",
    },
    BuiltinPluginSpec {
        slug: "slack",
        name: "Slack",
        description: "Read channels and recent messages via Slack Web API.",
        category: "communication",
        auth_kind: PluginAuthKind::ApiToken,
        tool_names: &["slack_list_channels", "slack_read_channel"],
        token_placeholder: "xoxb-... or op://vault/slack/bot_token",
        token_hint: "Use a Slack Bot token or op:// reference with channels:read and channels:history scopes.",
    },
    BuiltinPluginSpec {
        slug: "linear",
        name: "Linear",
        description: "Query teams and issues via Linear GraphQL API.",
        category: "developer",
        auth_kind: PluginAuthKind::ApiToken,
        tool_names: &["linear_list_issues"],
        token_placeholder: "lin_api_... or op://vault/linear/api_key",
        token_hint: "Create a personal API key in Linear (Settings > API) or pass an op:// reference.",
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
        "gmail" | "google" | "google-calendar" | "google-drive" | "google-sheets"
        | "google-workspace" => "Google",
        "github" => "GitHub",
        "slack" => "Slack",
        "linear" => "Linear",
        "stripe" => "Stripe",
        _ => "Provider",
    }
}

/// Returns `true` when Eigna's `/v1/plugins/oauth/*` broker supports 1-click browser OAuth for `slug`.
pub fn supports_broker_oauth(slug: &str) -> bool {
    matches!(
        slug.trim().to_ascii_lowercase().as_str(),
        "gmail"
            | "google-calendar"
            | "google-drive"
            | "google-sheets"
            | "google-workspace"
            | "github"
            | "slack"
            | "linear"
            | "stripe"
    )
}

/// Returns `true` for Google Workspace family plugins that share Google OAuth credentials.
pub fn is_google_workspace_slug(slug: &str) -> bool {
    matches!(
        slug.trim().to_ascii_lowercase().as_str(),
        "gmail" | "google-calendar" | "google-drive" | "google-sheets" | "google-workspace"
    )
}

/// Returns `true` when a plugin supports connecting multiple labeled accounts independently in Vault.
pub fn supports_multi_account(slug: &str) -> bool {
    is_google_workspace_slug(slug)
}

/// Primary 1-click CTA label (`Continue with Google`, `Continue with GitHub`, etc.).
pub fn oauth_provider_cta_label(slug: &str) -> String {
    format!("Continue with {}", oauth_provider_display(slug))
}

/// First-class Streamable HTTP MCP quick-fill preset shown in the Plugins view and Add MCP modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CustomMcpPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub name: &'static str,
    pub endpoint_url: &'static str,
    pub token_placeholder: &'static str,
    pub description: &'static str,
}

pub const CUSTOM_MCP_PRESETS: [CustomMcpPreset; 6] = [
    CustomMcpPreset {
        id: "whatsapp-business-mcp",
        label: "WhatsApp Business MCP",
        name: "WhatsApp Business MCP",
        endpoint_url: "https://mcp.facebook.com/whatsapp_business_tools",
        token_placeholder: "EAAG... or op://vault/whatsapp/token",
        description: "Official Meta Streamable HTTP MCP for WhatsApp Business tools.",
    },
    CustomMcpPreset {
        id: "eigna-hq-mcp",
        label: "Eigna HQ MCP",
        name: "Eigna HQ MCP",
        endpoint_url: "https://hq.eigna.ai/api/mcp",
        token_placeholder: "op://vault/eigna-hq/mcp_token",
        description: "Internal Eigna HQ operations Streamable HTTP MCP endpoint.",
    },
    CustomMcpPreset {
        id: "edel-markets",
        label: "Edel Markets",
        name: "Edel Markets",
        endpoint_url: "https://mcp.edel-api.xyz/mcp",
        token_placeholder: "EDEL_MCP_KEY_MAINNET or op://vault/edel/mainnet_key",
        description:
            "Spot, Perps, Swaps / RFQ, calibrated forecasts, risk checks, and gated trade actions.",
    },
    CustomMcpPreset {
        id: "onepassword-connect-mcp",
        label: "1Password Connect / MCP",
        name: "1Password Connect MCP",
        endpoint_url: "http://127.0.0.1:8080/mcp",
        token_placeholder: "op://vault/1password-connect/token",
        description: "Local or self-hosted 1Password Connect / MCP server template.",
    },
    CustomMcpPreset {
        id: "figma-mcp",
        label: "Figma MCP",
        name: "Figma MCP",
        endpoint_url: "https://mcp.figma.com/mcp",
        token_placeholder: "figd_... or op://vault/figma/token",
        description:
            "Official Figma Streamable HTTP MCP for design context, components, and variables.",
    },
    CustomMcpPreset {
        id: "custom-http-mcp",
        label: "Custom HTTP MCP",
        name: "",
        endpoint_url: "https://",
        token_placeholder: "Bearer token or op://vault/item/field",
        description: "Any Streamable HTTP MCP URL with live tools/list discovery.",
    },
];

pub fn custom_mcp_preset_by_id(id: &str) -> Option<CustomMcpPreset> {
    CUSTOM_MCP_PRESETS
        .iter()
        .copied()
        .find(|p| p.id.eq_ignore_ascii_case(id.trim()))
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

    #[test]
    fn builtin_catalog_includes_figma_and_blender_creative_plugins_and_figma_mcp_preset() {
        let figma = builtin_plugin_spec("figma").expect("figma builtin spec must exist");
        assert_eq!(figma.name, "Figma");
        assert_eq!(figma.category, "creative");
        assert_eq!(figma.auth_kind, PluginAuthKind::ApiToken);
        assert_eq!(figma.tool_names.len(), 6);
        assert!(figma.tool_names.contains(&"figma_get_me"));
        assert!(figma.tool_names.contains(&"figma_get_file"));
        assert!(figma.tool_names.contains(&"figma_get_file_components"));
        assert!(figma.tool_names.contains(&"figma_export_images"));
        assert!(figma.tool_names.contains(&"figma_list_comments"));
        assert!(figma.tool_names.contains(&"figma_post_comment"));

        let blender = builtin_plugin_spec("blender").expect("blender builtin spec must exist");
        assert_eq!(blender.name, "Blender");
        assert_eq!(blender.category, "creative");
        assert_eq!(blender.auth_kind, PluginAuthKind::ApiToken);
        assert_eq!(blender.tool_names.len(), 4);
        assert!(blender.tool_names.contains(&"blender_get_scene_info"));
        assert!(blender.tool_names.contains(&"blender_get_object_info"));
        assert!(blender
            .tool_names
            .contains(&"blender_get_viewport_screenshot"));
        assert!(blender.tool_names.contains(&"blender_execute_code"));

        let preset = custom_mcp_preset_by_id("figma-mcp").expect("figma-mcp preset must exist");
        assert_eq!(preset.endpoint_url, "https://mcp.figma.com/mcp");
    }
}
