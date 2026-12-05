use serde::{Deserialize, Serialize};
use std::collections::HashSet;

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
