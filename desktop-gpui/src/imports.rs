use serde::{Deserialize, Serialize};

/// Discovered local transcript summary from disk or `GET /api/imports/local-sessions`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalSessionSummary {
    pub id: String,
    pub source: String,
    pub title: String,
    pub path_hash: String,
    pub message_count: usize,
    pub updated_at: String,
    pub preview: String,
    #[serde(default, skip_serializing)]
    pub file_path: Option<String>,
}

/// Response payload from `GET /api/imports/local-sessions`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalSessionsResponse {
    pub sessions: Vec<LocalSessionSummary>,
    pub available: bool,
}

/// Request payload for `POST /api/imports/local-sessions/import`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImportLocalSessionPayload {
    pub session_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
}

/// Response payload from `POST /api/imports/local-sessions/import`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub channel_id: String,
    pub thread_id: String,
    pub agent_id: String,
    pub source: String,
    pub title: String,
    pub message_count: usize,
    #[serde(default)]
    pub warnings: Vec<String>,
}

/// UI status feedback for local session imports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportStatus {
    Idle,
    Importing { session_id: String },
    Imported(ImportResult),
    Failed { session_id: String, error: String },
}

pub fn parse_local_sessions_response(
    raw: &str,
) -> Result<LocalSessionsResponse, serde_json::Error> {
    serde_json::from_str(raw)
}

pub fn parse_import_result(raw: &str) -> Result<ImportResult, serde_json::Error> {
    serde_json::from_str(raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::AppState;

    const MOCK_LOCAL_SESSIONS_JSON: &str = r#"{
        "available": true,
        "sessions": [
            {
                "id": "claude-code:0123456789abcdef01234567",
                "source": "claude-code",
                "title": "Refactor checkout retry logic",
                "pathHash": "0123456789abcdef01234567",
                "messageCount": 14,
                "updatedAt": "2026-11-28T09:15:00Z",
                "preview": "All unit tests pass after moving retry backoff."
            },
            {
                "id": "codex:fedcba9876543210fedcba98",
                "source": "codex",
                "title": "Audit billing webhooks",
                "pathHash": "fedcba9876543210fedcba98",
                "messageCount": 8,
                "updatedAt": "2026-11-27T18:40:00Z",
                "preview": "Verified HMAC signature check on Stripe events."
            }
        ]
    }"#;

    const MOCK_IMPORT_RESULT_JSON: &str = r#"{
        "channelId": "ch-imported-42",
        "threadId": "th-imported-42",
        "agentId": "cw-engineering",
        "source": "claude-code",
        "title": "Refactor checkout retry logic",
        "messageCount": 14,
        "warnings": ["Skipped 1 malformed JSONL line."]
    }"#;

    #[test]
    fn parses_recorded_local_sessions_and_import_result() {
        let resp = parse_local_sessions_response(MOCK_LOCAL_SESSIONS_JSON).unwrap();
        assert!(resp.available);
        assert_eq!(resp.sessions.len(), 2);
        assert_eq!(resp.sessions[0].source, "claude-code");
        assert_eq!(resp.sessions[0].message_count, 14);
        assert_eq!(resp.sessions[1].source, "codex");

        let result = parse_import_result(MOCK_IMPORT_RESULT_JSON).unwrap();
        assert_eq!(result.channel_id, "ch-imported-42");
        assert_eq!(result.agent_id, "cw-engineering");
        assert_eq!(result.message_count, 14);
        assert_eq!(result.warnings.len(), 1);
    }

    #[test]
    fn updates_app_state_across_local_import_lifecycle() {
        let mut state = AppState::bootstrap();
        let resp = parse_local_sessions_response(MOCK_LOCAL_SESSIONS_JSON).unwrap();
        state.apply_local_sessions(resp);
        assert!(state.local_sessions_available);
        assert_eq!(state.local_sessions.len(), 2);

        state.start_local_import("claude-code:0123456789abcdef01234567");
        assert_eq!(
            state.import_status,
            ImportStatus::Importing {
                session_id: "claude-code:0123456789abcdef01234567".into()
            }
        );

        let result = parse_import_result(MOCK_IMPORT_RESULT_JSON).unwrap();
        state.finish_local_import(result.clone());
        assert_eq!(state.import_status, ImportStatus::Imported(result));

        state.fail_local_import("codex:fedcba9876543210fedcba98", "Session file not found");
        assert_eq!(
            state.import_status,
            ImportStatus::Failed {
                session_id: "codex:fedcba9876543210fedcba98".into(),
                error: "Session file not found".into()
            }
        );
    }
}
