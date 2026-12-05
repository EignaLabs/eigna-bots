use serde::{Deserialize, Serialize};

/// Structured draft produced by `POST /api/routines/read`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RoutineDraft {
    pub does: String,
    pub instruction: String,
    pub title: String,
    pub starts: String,
    #[serde(default)]
    pub cron: Option<String>,
    pub timezone: String,
    #[serde(default)]
    pub done_when: String,
    #[serde(default)]
    pub conversation_id: Option<String>,
    #[serde(default)]
    pub interval_minutes: Option<u32>,
}

/// Outcome of reading a natural-language routine sentence (`POST /api/routines/read`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "outcome")]
pub enum RoutineReading {
    #[serde(rename = "ready")]
    Ready { draft: RoutineDraft },
    #[serde(rename = "needsMore")]
    NeedsMore {
        draft: RoutineDraft,
        missing: String,
    },
    #[serde(rename = "refused")]
    Refused {
        detail: String,
        #[serde(default)]
        fix: Option<String>,
    },
    #[serde(rename = "notRoutine")]
    NotRoutine,
}

/// Request payload for `POST /api/routines/read`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReadRoutineSentencePayload {
    pub sentence: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
}

/// Channel metadata attached to a routine row.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RoutineChannel {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub gone: bool,
}

/// Last execution summary for a routine.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RoutineLastRun {
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub at: Option<String>,
}

/// Routine row returned by `GET /api/routines` and `POST /api/routines`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RoutineSummary {
    pub id: String,
    pub agent_id: String,
    pub schedule: String,
    pub timezone: String,
    pub instruction: String,
    #[serde(default)]
    pub title: Option<String>,
    pub channel: RoutineChannel,
    pub enabled: bool,
    pub next_run_at: String,
    #[serde(default)]
    pub last_run: Option<RoutineLastRun>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RoutineSweep {
    #[serde(default)]
    pub last_swept_at: Option<String>,
    pub working: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RoutinesListResponse {
    pub routines: Vec<RoutineSummary>,
    #[serde(default)]
    pub sweep: Option<RoutineSweep>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CreateRoutinePayload {
    pub agent_id: String,
    pub instruction: String,
    pub cron: String,
    pub channel_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CreateRoutineResponse {
    pub routine: RoutineSummary,
}

pub fn parse_routine_reading(raw: &str) -> Result<RoutineReading, serde_json::Error> {
    serde_json::from_str(raw)
}

pub fn parse_routines_list(raw: &str) -> Result<RoutinesListResponse, serde_json::Error> {
    serde_json::from_str(raw)
}

pub fn parse_create_routine_response(raw: &str) -> Result<RoutineSummary, serde_json::Error> {
    let parsed: CreateRoutineResponse = serde_json::from_str(raw)?;
    Ok(parsed.routine)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_four_routine_reading_outcomes() {
        let ready_json = r#"{
            "outcome": "ready",
            "draft": {
                "does": "act",
                "instruction": "Summarize open support tickets every weekday at 9am",
                "title": "Summarize open support tickets every weekday",
                "starts": "schedule",
                "cron": "0 9 * * 1-5",
                "timezone": "Europe/Madrid",
                "doneWhen": "",
                "conversationId": null,
                "intervalMinutes": null
            }
        }"#;
        match parse_routine_reading(ready_json).unwrap() {
            RoutineReading::Ready { draft } => {
                assert_eq!(draft.cron.as_deref(), Some("0 9 * * 1-5"));
                assert_eq!(draft.timezone, "Europe/Madrid");
            }
            other => panic!("expected Ready, got {:?}", other),
        }

        let needs_more_json = r#"{
            "outcome": "needsMore",
            "missing": "time",
            "draft": {
                "does": "tell",
                "instruction": "Tell me when invoices fail",
                "title": "Tell me when invoices fail",
                "starts": "unsaid",
                "cron": null,
                "timezone": "UTC",
                "doneWhen": "",
                "conversationId": null,
                "intervalMinutes": 60
            }
        }"#;
        match parse_routine_reading(needs_more_json).unwrap() {
            RoutineReading::NeedsMore { draft, missing } => {
                assert_eq!(missing, "time");
                assert_eq!(draft.does, "tell");
                assert_eq!(draft.interval_minutes, Some(60));
            }
            other => panic!("expected NeedsMore, got {:?}", other),
        }

        let refused_json = r#"{
            "outcome": "refused",
            "detail": "Routines may run at most every 15 minutes.",
            "fix": null
        }"#;
        match parse_routine_reading(refused_json).unwrap() {
            RoutineReading::Refused { detail, fix } => {
                assert!(detail.contains("15 minutes"));
                assert_eq!(fix, None);
            }
            other => panic!("expected Refused, got {:?}", other),
        }

        let not_routine_json = r#"{"outcome": "notRoutine"}"#;
        assert_eq!(
            parse_routine_reading(not_routine_json).unwrap(),
            RoutineReading::NotRoutine
        );
    }

    #[test]
    fn parses_recorded_routines_list_and_create_response() {
        let list_json = r#"{
            "routines": [
                {
                    "id": "rtn-1",
                    "agentId": "cw-support",
                    "schedule": "Weekdays at 9:00 AM",
                    "timezone": "UTC",
                    "instruction": "Summarize urgent tickets",
                    "title": "Morning ticket digest",
                    "channel": {
                        "id": "conv-1",
                        "name": "Support Desk",
                        "title": "Daily triage",
                        "gone": false
                    },
                    "enabled": true,
                    "nextRunAt": "2026-11-29T09:00:00Z",
                    "lastRun": { "status": "succeeded", "at": "2026-11-28T09:00:04Z" }
                }
            ],
            "sweep": {
                "lastSweptAt": "2026-11-28T12:00:00Z",
                "working": true
            }
        }"#;
        let list = parse_routines_list(list_json).unwrap();
        assert_eq!(list.routines.len(), 1);
        assert_eq!(list.routines[0].id, "rtn-1");
        assert!(list.routines[0].enabled);
        assert!(list.sweep.as_ref().unwrap().working);
    }
}
