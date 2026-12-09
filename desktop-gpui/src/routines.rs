use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

fn default_true() -> bool {
    true
}

/// Minimum permitted interval between scheduled routine runs (owner & server cadence cap).
pub const MIN_ROUTINE_INTERVAL_MINUTES: u32 = 15;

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

/// Routine row returned by `GET /api/routines`, `POST /api/routines`, and persisted locally.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RoutineSummary {
    pub id: String,
    pub agent_id: String,
    #[serde(default)]
    pub bot_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    pub schedule: String,
    #[serde(default)]
    pub cron: Option<String>,
    #[serde(default)]
    pub interval_minutes: Option<u32>,
    pub timezone: String,
    pub instruction: String,
    #[serde(default)]
    pub title: Option<String>,
    pub channel: RoutineChannel,
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// When true, syncs to Eigna's 24/7 Cloud Bot Routine scheduler (`/v1/bots/routines/*`)
    /// so the routine keeps running while local devices are offline or asleep.
    #[serde(default = "default_true")]
    pub run_when_offline: bool,
    /// True once synced with Eigna's 24/7 Cloud Bot Routine scheduler.
    #[serde(default)]
    pub cloud_synced: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_vm_id: Option<String>,
    pub next_run_at: String,
    #[serde(default)]
    pub last_run: Option<RoutineLastRun>,
    #[serde(default)]
    pub last_run_epoch_secs: Option<i64>,
    #[serde(default)]
    pub last_summary: Option<String>,
}

impl RoutineSummary {
    /// Returns `true` when this routine is scoped to a Bot Group instead of a single Bot.
    pub fn is_group_routine(&self) -> bool {
        self.group_id
            .as_deref()
            .map(str::trim)
            .is_some_and(|s| !s.is_empty())
    }

    /// Returns `true` iff this routine belongs strictly to individual Bot `bot_id` (never a Group).
    pub fn belongs_to_bot(&self, bot_id: &str) -> bool {
        !self.is_group_routine() && self.effective_bot_id() == bot_id
    }

    /// Returns `true` iff this routine belongs strictly to Group `group_id`.
    pub fn belongs_to_group(&self, group_id: &str) -> bool {
        self.group_id.as_deref().map(str::trim) == Some(group_id)
    }

    /// Resolves the Bot ID bound to this routine, defaulting to `cw-general` (Orchestrator Bot).
    pub fn effective_bot_id(&self) -> &str {
        self.bot_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                let a = self.agent_id.trim();
                if a.is_empty() {
                    None
                } else {
                    Some(a)
                }
            })
            .unwrap_or("cw-general")
    }

    /// Resolves a 5-field cron expression from `self.cron` or human-readable `self.schedule`.
    pub fn effective_cron(&self) -> Option<String> {
        if let Some(ref c) = self.cron {
            let trimmed = c.trim();
            if trimmed.split_whitespace().count() == 5 {
                return Some(trimmed.to_string());
            }
        }
        extract_cron_from_schedule(&self.schedule)
    }
}

/// Migrates any legacy routine lacking both `bot_id` and `group_id` onto `ORCHESTRATOR_BOT_ID`
/// (`cw-general`) so zero user routines are lost after moving Routines inside Bots & Groups.
pub fn migrate_unscoped_routines(routines: &mut [RoutineSummary]) -> usize {
    let mut migrated = 0usize;
    for rtn in routines.iter_mut() {
        let has_group = rtn
            .group_id
            .as_deref()
            .map(str::trim)
            .is_some_and(|s| !s.is_empty());
        let has_bot = rtn
            .bot_id
            .as_deref()
            .map(str::trim)
            .is_some_and(|s| !s.is_empty());
        if !has_group && !has_bot {
            rtn.bot_id = Some(crate::state::ORCHESTRATOR_BOT_ID.to_string());
            rtn.agent_id = crate::state::ORCHESTRATOR_BOT_ID.to_string();
            migrated += 1;
        }
    }
    migrated
}

/// Human-friendly schedule label for common cron presets.
pub fn format_schedule_label(cron: &str) -> String {
    match cron.trim() {
        "*/15 * * * *" => "Every 15m (*/15 * * * *)".to_string(),
        "*/30 * * * *" => "Every 30m (*/30 * * * *)".to_string(),
        "0 * * * *" => "Hourly (0 * * * *)".to_string(),
        "0 9 * * *" => "Daily 9:00 (0 9 * * *)".to_string(),
        "30 8 * * 1-5" => "Weekdays 8:30 (30 8 * * 1-5)".to_string(),
        "0 9 * * 1-5" => "Weekdays 9:00 (0 9 * * 1-5)".to_string(),
        other => format!("Scheduled ({other})"),
    }
}

/// Deterministic wall-clock representation for pure local cron evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalWallClock {
    pub epoch_secs: i64,
    pub year: i32,
    pub month: u8,
    pub day: u8,
    /// Day of week in standard cron numbering: `0` = Sunday, `1` = Monday, ..., `6` = Saturday.
    pub weekday: u8,
    pub hour: u8,
    pub minute: u8,
}

impl LocalWallClock {
    /// Converts a Unix timestamp + local UTC offset (seconds east of UTC) into calendar fields
    /// using Howard Hinnant's civil-from-days algorithm (zero external dependencies).
    pub fn from_epoch_with_offset(epoch_secs: i64, utc_offset_secs: i64) -> Self {
        let local_secs = epoch_secs.saturating_add(utc_offset_secs);
        let days = local_secs.div_euclid(86_400);
        let secs_of_day = local_secs.rem_euclid(86_400);
        let hour = (secs_of_day / 3_600) as u8;
        let minute = ((secs_of_day % 3_600) / 60) as u8;
        // 1970-01-01 was a Thursday (weekday 4).
        let weekday = (days + 4).rem_euclid(7) as u8;

        let z = days + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = (z - era * 146_097) as u64;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe as i64 + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = (y + if m <= 2 { 1 } else { 0 }) as i32;

        Self {
            epoch_secs,
            year,
            month: m as u8,
            day: d as u8,
            weekday,
            hour,
            minute,
        }
    }

    pub fn format_hhmm(&self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }
}

fn parse_signed_hhmm_offset(raw: &str) -> Option<i64> {
    let s = raw.trim();
    if s.len() < 5 {
        return None;
    }
    let sign = match s.as_bytes()[0] {
        b'+' => 1i64,
        b'-' => -1i64,
        _ => return None,
    };
    let hours: i64 = s.get(1..3)?.parse().ok()?;
    let mins: i64 = s.get(3..5)?.parse().ok()?;
    if hours > 14 || mins >= 60 {
        return None;
    }
    Some(sign * (hours * 3600 + mins * 60))
}

fn cached_local_utc_offset_secs() -> i64 {
    static OFFSET: OnceLock<i64> = OnceLock::new();
    *OFFSET.get_or_init(|| {
        #[cfg(unix)]
        {
            if let Ok(out) = std::process::Command::new("/bin/date").arg("+%z").output() {
                if out.status.success() {
                    let s = String::from_utf8_lossy(&out.stdout);
                    if let Some(secs) = parse_signed_hhmm_offset(&s) {
                        return secs;
                    }
                }
            }
        }
        0
    })
}

pub fn current_local_wall_clock() -> LocalWallClock {
    let epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    LocalWallClock::from_epoch_with_offset(epoch, cached_local_utc_offset_secs())
}

/// Extracts a canonical 5-field cron expression from human-readable schedule strings.
pub fn extract_cron_from_schedule(schedule: &str) -> Option<String> {
    let trimmed = schedule.trim();
    if trimmed.split_whitespace().count() == 5 {
        return Some(trimmed.to_string());
    }
    if let Some(start) = trimmed.find('(') {
        if let Some(end) = trimmed[start + 1..].find(')') {
            let inner = trimmed[start + 1..start + 1 + end].trim();
            if inner.split_whitespace().count() == 5 {
                return Some(inner.to_string());
            }
        }
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("every 15") {
        Some("*/15 * * * *".into())
    } else if lower.contains("every 30") {
        Some("*/30 * * * *".into())
    } else if lower.contains("every hour") || lower.contains("hourly") {
        Some("0 * * * *".into())
    } else if lower.contains("weekday") && lower.contains("8:30") {
        Some("30 8 * * 1-5".into())
    } else if lower.contains("weekday") && lower.contains("9") {
        Some("0 9 * * 1-5".into())
    } else if lower.contains("friday") && lower.contains("4") {
        Some("0 16 * * 5".into())
    } else if lower.contains("daily") || lower.contains("every day") {
        Some("0 9 * * *".into())
    } else {
        None
    }
}

/// Parses one cron field (`*`, `*/N`, `A`, `A-B`, `A-B/N`, or comma-separated list) and tests
/// whether `value` matches. Rejects malformed fields cleanly.
fn cron_field_matches(field: &str, value: u8, min_val: u8, max_val: u8, is_dow: bool) -> bool {
    let clean = field.trim();
    if clean.is_empty() {
        return false;
    }
    for part in clean.split(',') {
        let part = part.trim();
        let (range_part, step) = if let Some((lhs, rhs)) = part.split_once('/') {
            let Ok(st) = rhs.parse::<u8>() else {
                continue;
            };
            if st == 0 {
                continue;
            }
            (lhs, st)
        } else {
            (part, 1u8)
        };

        let (start, end) = if range_part == "*" {
            (min_val, max_val)
        } else if let Some((a, b)) = range_part.split_once('-') {
            let (Ok(mut s), Ok(mut e)) = (a.parse::<u8>(), b.parse::<u8>()) else {
                continue;
            };
            if is_dow {
                if s == 7 {
                    s = 0;
                }
                if e == 7 {
                    e = 0;
                }
            }
            (s, e)
        } else {
            let Ok(mut single) = range_part.parse::<u8>() else {
                continue;
            };
            if is_dow && single == 7 {
                single = 0;
            }
            if step == 1 {
                if value == single {
                    return true;
                }
                continue;
            }
            (single, max_val)
        };

        if start > max_val || end > max_val || start > end {
            continue;
        }
        if value >= start && value <= end && (value - start).is_multiple_of(step) {
            return true;
        }
    }
    false
}

/// Validates that a 5-field cron expression respects the `>= 15 minute` minimum cadence cap.
fn cron_respects_min_cadence(min_field: &str) -> bool {
    let trimmed = min_field.trim();
    if trimmed == "*" {
        return false;
    }
    if let Some(step_str) = trimmed.strip_prefix("*/") {
        let Ok(step) = step_str.parse::<u32>() else {
            return false;
        };
        return step >= MIN_ROUTINE_INTERVAL_MINUTES;
    }
    // Check explicit minute list spacing (e.g. `0,5,10` violates 15m cap; `0,30` is valid).
    if trimmed.contains(',') {
        let mut mins: Vec<i32> = trimmed
            .split(',')
            .filter_map(|p| p.trim().parse::<i32>().ok())
            .collect();
        if mins.len() < 2 {
            return false;
        }
        mins.sort_unstable();
        for pair in mins.windows(2) {
            if pair[1] - pair[0] < MIN_ROUTINE_INTERVAL_MINUTES as i32 {
                return false;
            }
        }
        // Also check wrap-around gap across the hour boundary.
        if (60 - mins[mins.len() - 1]) + mins[0] < MIN_ROUTINE_INTERVAL_MINUTES as i32 {
            return false;
        }
        return true;
    }
    // Single fixed minute (e.g. `0` or `30`) runs at most once per hour.
    trimmed.parse::<u8>().is_ok_and(|m| m < 60)
}

/// Pure deterministic scheduler check: returns `true` iff `routine` is enabled, respects the
/// minimum 15-minute cadence rule, matches `now_local`, and has NOT already run in the current
/// scheduled window (zero double-firing).
pub fn is_routine_due(routine: &RoutineSummary, now_local: LocalWallClock) -> bool {
    if !routine.enabled {
        return false;
    }

    let slot_start_epoch = now_local.epoch_secs - now_local.epoch_secs.rem_euclid(60);

    // Pure interval-based routine (when no 5-field cron is present).
    if let Some(interval_mins) = routine.interval_minutes {
        if routine.effective_cron().is_none() {
            if interval_mins < MIN_ROUTINE_INTERVAL_MINUTES {
                return false;
            }
            let min_delta_secs = (interval_mins as i64) * 60;
            return match routine.last_run_epoch_secs {
                None => true,
                Some(last) => now_local.epoch_secs.saturating_sub(last) >= min_delta_secs,
            };
        }
    }

    let Some(cron) = routine.effective_cron() else {
        return false;
    };
    let fields: Vec<&str> = cron.split_whitespace().collect();
    if fields.len() != 5 {
        return false;
    }
    if !cron_respects_min_cadence(fields[0]) {
        return false;
    }

    let matches_now = cron_field_matches(fields[0], now_local.minute, 0, 59, false)
        && cron_field_matches(fields[1], now_local.hour, 0, 23, false)
        && cron_field_matches(fields[2], now_local.day, 1, 31, false)
        && cron_field_matches(fields[3], now_local.month, 1, 12, false)
        && cron_field_matches(fields[4], now_local.weekday, 0, 6, true);
    if !matches_now {
        return false;
    }

    // Deduplicate within the same minute slot (and enforce >= 14m guard against clock jitter).
    if let Some(last) = routine.last_run_epoch_secs {
        if last >= slot_start_epoch {
            return false;
        }
        if now_local.epoch_secs.saturating_sub(last) < 14 * 60 {
            return false;
        }
    }
    true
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

// ── 24/7 Cloud Bot Routines Gateway Contract (`/v1/bots/routines/*`, B19) ───────────────────

/// Server-side scheduled Cloud Bot Routine returned by `GET /v1/bots/routines` and
/// `PUT /v1/bots/routines/{routine_id}`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CloudBotRoutine {
    pub id: String,
    pub bot_id: String,
    #[serde(default)]
    pub bot_name: String,
    #[serde(default)]
    pub group_id: Option<String>,
    pub title: String,
    pub instruction: String,
    #[serde(default)]
    pub cron: Option<String>,
    #[serde(default)]
    pub interval_minutes: Option<i32>,
    #[serde(default)]
    pub timezone: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub run_when_offline: bool,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub target_vm_id: Option<String>,
    #[serde(default)]
    pub last_run_at: Option<String>,
    #[serde(default)]
    pub last_run_status: Option<String>,
    #[serde(default)]
    pub last_output_preview: Option<String>,
    #[serde(default)]
    pub next_run_at: Option<String>,
    #[serde(default)]
    pub updated_at: String,
}

/// Recorded execution summary of a single 24/7 Cloud Bot Routine run returned by
/// `POST /v1/bots/routines/{routine_id}/run` and `GET /v1/bots/routines/runs`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CloudBotRoutineRun {
    pub run_id: String,
    pub routine_id: String,
    pub bot_id: String,
    #[serde(default)]
    pub bot_name: String,
    #[serde(default)]
    pub group_id: Option<String>,
    pub title: String,
    #[serde(default)]
    pub trigger: String,
    pub status: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub output: String,
    #[serde(default)]
    pub output_preview: String,
    #[serde(default)]
    pub error_code: Option<String>,
    #[serde(default)]
    pub duration_ms: i64,
    pub ran_at: String,
}

/// Request payload for `PUT /v1/bots/routines/{routine_id}`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpsertCloudBotRoutineRequest {
    pub bot_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bot_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    pub title: String,
    pub instruction: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cron: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interval_minutes: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
    pub enabled: bool,
    pub run_when_offline: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_vm_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ListCloudBotRoutinesResponse {
    #[serde(default)]
    pub object: String,
    #[serde(default)]
    pub data: Vec<CloudBotRoutine>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeleteCloudBotRoutineResponse {
    pub deleted: bool,
    pub id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ListCloudBotRoutineRunsResponse {
    #[serde(default)]
    pub object: String,
    #[serde(default)]
    pub data: Vec<CloudBotRoutineRun>,
}

/// Resolves a valid IANA timezone identifier for the local machine (e.g. `Europe/Madrid`),
/// falling back cleanly to `UTC` whenever unavailable so gateway IANA validation always succeeds.
pub fn detect_local_iana_timezone() -> String {
    if let Ok(tz) = std::env::var("TZ") {
        let trimmed = tz.trim().trim_start_matches(':');
        if trimmed.contains('/') && !trimmed.contains("..") && trimmed.len() <= 64 {
            return trimmed.to_string();
        }
    }
    #[cfg(unix)]
    {
        if let Ok(link) = std::fs::read_link("/etc/localtime") {
            let s = link.to_string_lossy();
            if let Some((_, zone)) = s.rsplit_once("zoneinfo/") {
                let clean = zone.trim_start_matches('/');
                if !clean.is_empty() && clean.len() <= 64 {
                    return clean.to_string();
                }
            }
        }
    }
    "UTC".to_string()
}

/// Normalizes UI timezone placeholders (`""`, `"Local"`) to a real IANA timezone string.
pub fn normalize_iana_timezone(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("local") {
        detect_local_iana_timezone()
    } else {
        trimmed.to_string()
    }
}

impl RoutineSummary {
    /// Builds a gateway `PUT /v1/bots/routines/{routine_id}` request body for 24/7 Cloud sync.
    pub fn to_cloud_upsert(&self, bot_name: &str, model: &str) -> UpsertCloudBotRoutineRequest {
        let cron = self.effective_cron();
        let interval_minutes = if cron.is_some() {
            None
        } else {
            self.interval_minutes
                .map(|m| m.max(MIN_ROUTINE_INTERVAL_MINUTES) as i32)
        };
        let title_clean: String = self
            .title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| self.instruction.trim())
            .chars()
            .take(160)
            .collect();
        let instr_clean: String = self.instruction.trim().chars().take(8000).collect();
        let clean_model = if model.trim().is_empty() {
            "eigna-base"
        } else {
            model.trim()
        };
        UpsertCloudBotRoutineRequest {
            bot_id: self.effective_bot_id().to_string(),
            bot_name: (!bot_name.trim().is_empty())
                .then(|| bot_name.trim().chars().take(120).collect()),
            group_id: self.group_id.clone().filter(|s| !s.trim().is_empty()),
            title: if title_clean.is_empty() {
                "Scheduled routine".into()
            } else {
                title_clean
            },
            instruction: if instr_clean.is_empty() {
                "Check status and summarize updates.".into()
            } else {
                instr_clean
            },
            cron: cron.or_else(|| {
                if interval_minutes.is_none() {
                    Some("0 9 * * 1-5".to_string())
                } else {
                    None
                }
            }),
            interval_minutes,
            timezone: Some(normalize_iana_timezone(&self.timezone)),
            enabled: self.enabled,
            run_when_offline: self.run_when_offline,
            model: Some(clean_model.to_string()),
            target_vm_id: self.target_vm_id.clone().filter(|s| !s.trim().is_empty()),
        }
    }

    /// Hydrates a local [`RoutineSummary`] from an authoritative server [`CloudBotRoutine`].
    pub fn from_cloud(cloud: &CloudBotRoutine) -> Self {
        let schedule = cloud
            .cron
            .as_deref()
            .map(format_schedule_label)
            .or_else(|| cloud.interval_minutes.map(|m| format!("Every {m}m")))
            .unwrap_or_else(|| "Scheduled".into());
        let is_group = cloud
            .group_id
            .as_deref()
            .map(str::trim)
            .is_some_and(|s| !s.is_empty());
        let last_run = cloud.last_run_at.as_ref().map(|at| RoutineLastRun {
            status: cloud.last_run_status.clone(),
            at: Some(at.clone()),
        });
        Self {
            id: cloud.id.clone(),
            agent_id: cloud.bot_id.clone(),
            bot_id: (!is_group).then(|| cloud.bot_id.clone()),
            group_id: cloud.group_id.clone().filter(|s| !s.trim().is_empty()),
            schedule,
            cron: cloud.cron.clone(),
            interval_minutes: cloud.interval_minutes.and_then(|m| u32::try_from(m).ok()),
            timezone: if cloud.timezone.trim().is_empty() {
                "UTC".into()
            } else {
                cloud.timezone.clone()
            },
            instruction: cloud.instruction.clone(),
            title: Some(cloud.title.clone()),
            channel: RoutineChannel {
                id: format!("cloud-rtn-{}", cloud.id),
                name: (!cloud.bot_name.trim().is_empty()).then(|| cloud.bot_name.clone()),
                title: Some(cloud.title.clone()),
                gone: false,
            },
            enabled: cloud.enabled,
            run_when_offline: cloud.run_when_offline,
            cloud_synced: true,
            target_vm_id: cloud.target_vm_id.clone(),
            next_run_at: cloud
                .next_run_at
                .clone()
                .unwrap_or_else(|| "Next scheduled slot".into()),
            last_run,
            last_run_epoch_secs: None,
            last_summary: cloud.last_output_preview.clone(),
        }
    }
}

/// Merges authoritative remote 24/7 Cloud routines into local `routines`, respecting tombstoned
/// deletions and preserving local-only routines (`run_when_offline == false`).
pub fn merge_cloud_routines(
    local: &mut Vec<RoutineSummary>,
    remote: Vec<CloudBotRoutine>,
    deleted_ids: &[String],
) -> usize {
    let mut updated = 0usize;
    for cloud in remote {
        if deleted_ids.iter().any(|d| d == &cloud.id) {
            continue;
        }
        let converted = RoutineSummary::from_cloud(&cloud);
        if let Some(existing) = local.iter_mut().find(|r| r.id == cloud.id) {
            existing.title = converted.title;
            existing.instruction = converted.instruction;
            existing.cron = converted.cron;
            existing.interval_minutes = converted.interval_minutes;
            existing.schedule = converted.schedule;
            existing.timezone = converted.timezone;
            existing.enabled = converted.enabled;
            existing.run_when_offline = converted.run_when_offline;
            existing.cloud_synced = true;
            existing.target_vm_id = converted.target_vm_id;
            existing.next_run_at = converted.next_run_at;
            if converted.last_run.is_some() {
                existing.last_run = converted.last_run;
            }
            if converted.last_summary.is_some() {
                existing.last_summary = converted.last_summary;
            }
        } else {
            local.push(converted);
        }
        updated += 1;
    }
    updated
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

    fn make_routine(cron: Option<&str>, interval: Option<u32>, enabled: bool) -> RoutineSummary {
        RoutineSummary {
            id: "rtn-test".into(),
            agent_id: "cw-general".into(),
            bot_id: Some("cw-inbox".into()),
            group_id: None,
            schedule: cron
                .map(|c| format!("Scheduled ({c})"))
                .unwrap_or_else(|| "Interval".into()),
            cron: cron.map(str::to_string),
            interval_minutes: interval,
            timezone: "Local".into(),
            instruction: "Check Gmail for cloud credits and draft replies".into(),
            title: Some("Credits & Inbox".into()),
            channel: RoutineChannel {
                id: "conv-1".into(),
                name: Some("Inbox Bot".into()),
                title: Some("Credits & Inbox".into()),
                gone: false,
            },
            enabled,
            run_when_offline: true,
            cloud_synced: false,
            target_vm_id: None,
            next_run_at: "Next slot".into(),
            last_run: None,
            last_run_epoch_secs: None,
            last_summary: None,
        }
    }

    #[test]
    fn migrates_legacy_unscoped_routines_and_isolates_bot_vs_group_scopes() {
        let mut legacy = make_routine(Some("*/30 * * * *"), None, true);
        legacy.id = "rtn-legacy".into();
        legacy.bot_id = None;
        legacy.group_id = None;
        legacy.agent_id = "stale-agent".into();

        let mut bot_rtn = make_routine(Some("0 * * * *"), None, true);
        bot_rtn.id = "rtn-bot".into();
        bot_rtn.bot_id = Some("cw-coding".into());
        bot_rtn.group_id = None;

        let mut group_rtn = make_routine(Some("30 8 * * 1-5"), None, true);
        group_rtn.id = "rtn-group".into();
        group_rtn.bot_id = None;
        group_rtn.group_id = Some("grp-launch".into());

        let mut list = vec![legacy, bot_rtn, group_rtn];
        let migrated = migrate_unscoped_routines(&mut list);
        assert_eq!(migrated, 1);

        // Legacy unscoped routine migrated cleanly to Orchestrator Bot.
        assert!(list[0].belongs_to_bot(crate::state::ORCHESTRATOR_BOT_ID));
        assert!(!list[0].is_group_routine());

        // Individual Bot routine stays isolated to its Bot.
        assert!(list[1].belongs_to_bot("cw-coding"));
        assert!(!list[1].belongs_to_bot(crate::state::ORCHESTRATOR_BOT_ID));
        assert!(!list[1].belongs_to_group("grp-launch"));

        // Group routine stays isolated to its Group and never leaks into Bot lists.
        assert!(list[2].is_group_routine());
        assert!(list[2].belongs_to_group("grp-launch"));
        assert!(!list[2].belongs_to_bot("cw-coding"));
        assert!(!list[2].belongs_to_bot(crate::state::ORCHESTRATOR_BOT_ID));

        // JSON roundtrip preserves groupId when present and omits it when None.
        let group_json = serde_json::to_string(&list[2]).unwrap();
        assert!(group_json.contains("\"groupId\":\"grp-launch\""));
        let decoded: RoutineSummary = serde_json::from_str(&group_json).unwrap();
        assert_eq!(decoded.group_id.as_deref(), Some("grp-launch"));

        let bot_json = serde_json::to_string(&list[1]).unwrap();
        assert!(!bot_json.contains("groupId"));

        // Weekdays 8:30 schedule parses cleanly.
        assert_eq!(
            extract_cron_from_schedule("Weekdays 8:30").as_deref(),
            Some("30 8 * * 1-5")
        );
    }

    #[test]
    fn evaluates_cron_and_interval_schedules_with_dedup_and_15_min_cap() {
        // Tuesday 2026-12-08 09:00:00 UTC -> weekday = 2 (Tuesday).
        let tue_0900 = LocalWallClock::from_epoch_with_offset(1_796_720_400, 0);
        assert_eq!((tue_0900.year, tue_0900.month, tue_0900.day), (2026, 12, 8));
        assert_eq!(
            (tue_0900.hour, tue_0900.minute, tue_0900.weekday),
            (9, 0, 2)
        );

        // 1. Every 15 minutes (`*/15 * * * *`) fires at :00, :15, :30, :45 and NOT at :07.
        let mut r15 = make_routine(Some("*/15 * * * *"), None, true);
        assert_eq!(r15.effective_bot_id(), "cw-inbox");
        assert!(is_routine_due(&r15, tue_0900));
        let tue_0907 = LocalWallClock::from_epoch_with_offset(tue_0900.epoch_secs + 7 * 60, 0);
        assert!(!is_routine_due(&r15, tue_0907));
        let tue_0915 = LocalWallClock::from_epoch_with_offset(tue_0900.epoch_secs + 15 * 60, 0);
        assert!(is_routine_due(&r15, tue_0915));

        // Dedup within the same scheduled window (e.g. second 30s tick at 09:00:30).
        r15.last_run_epoch_secs = Some(tue_0900.epoch_secs + 5);
        let tue_0900_35 = LocalWallClock::from_epoch_with_offset(tue_0900.epoch_secs + 35, 0);
        assert!(!is_routine_due(&r15, tue_0900_35));
        // Next window at 09:15 fires cleanly.
        assert!(is_routine_due(&r15, tue_0915));

        // 2. Every 30 minutes (`*/30 * * * *`).
        let r30 = make_routine(Some("*/30 * * * *"), None, true);
        assert!(is_routine_due(&r30, tue_0900));
        assert!(!is_routine_due(&r30, tue_0915));
        let tue_0930 = LocalWallClock::from_epoch_with_offset(tue_0900.epoch_secs + 30 * 60, 0);
        assert!(is_routine_due(&r30, tue_0930));

        // 3. Hourly (`0 * * * *`).
        let r_hourly = make_routine(Some("0 * * * *"), None, true);
        assert!(is_routine_due(&r_hourly, tue_0900));
        assert!(!is_routine_due(&r_hourly, tue_0930));

        // 4. Weekday 9am (`0 9 * * 1-5`) fires Tuesday 9am, skips Sunday 9am.
        let r_wd = make_routine(Some("0 9 * * 1-5"), None, true);
        assert!(is_routine_due(&r_wd, tue_0900));
        // Sunday 2026-12-06 09:00 UTC (2 days earlier).
        let sun_0900 = LocalWallClock::from_epoch_with_offset(tue_0900.epoch_secs - 2 * 86_400, 0);
        assert_eq!(sun_0900.weekday, 0);
        assert!(!is_routine_due(&r_wd, sun_0900));

        // 5. Paused routine never fires.
        let r_paused = make_routine(Some("*/15 * * * *"), None, false);
        assert!(!is_routine_due(&r_paused, tue_0900));

        // 6. < 15 minute schedules (`*/5 * * * *` and `interval_minutes: 5`) are strictly refused.
        let r_too_fast_cron = make_routine(Some("*/5 * * * *"), None, true);
        assert!(!is_routine_due(&r_too_fast_cron, tue_0900));
        let r_too_fast_int = make_routine(None, Some(5), true);
        assert!(!is_routine_due(&r_too_fast_int, tue_0900));

        // 7. Interval >= 15 minutes fires on first run, dedups until 30m elapsed.
        let mut r_int = make_routine(None, Some(30), true);
        assert!(is_routine_due(&r_int, tue_0900));
        r_int.last_run_epoch_secs = Some(tue_0900.epoch_secs);
        assert!(!is_routine_due(&r_int, tue_0915));
        assert!(is_routine_due(&r_int, tue_0930));
    }
}
