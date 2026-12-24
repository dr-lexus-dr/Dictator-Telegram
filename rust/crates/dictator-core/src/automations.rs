use crate::paths::write_atomic;
use anyhow::{bail, Context, Result};
use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Schedule {
    /// Run once at an RFC 3339 / `YYYY-MM-DD HH:MM` (UTC) timestamp.
    Once { at: String },
    /// Run repeatedly with a fixed interval.
    Every { seconds: u64 },
    /// Run every day at `HH:MM` UTC.
    Daily { at: String },
    /// Five-field cron expression: minute hour day-of-month month day-of-week.
    Cron { expr: String },
}

impl Schedule {
    pub fn next_after(&self, now: i64) -> Result<Option<i64>> {
        match self {
            Schedule::Once { at } => {
                let ts = parse_datetime(at)?;
                Ok((ts > now).then_some(ts))
            }
            Schedule::Every { seconds } => {
                if *seconds == 0 {
                    bail!("interval must be at least 1 second");
                }
                let seconds = i64::try_from(*seconds).context("interval is too large")?;
                Ok(Some(now.saturating_add(seconds)))
            }
            Schedule::Daily { at } => Ok(Some(next_daily(at, now)?)),
            Schedule::Cron { expr } => next_cron(expr, now).map(Some),
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Schedule::Once { at } => format!("once at {at} UTC"),
            Schedule::Every { seconds } => format!("every {seconds}s"),
            Schedule::Daily { at } => format!("daily at {at} UTC"),
            Schedule::Cron { expr } => format!("cron `{expr}`"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Automation {
    pub id: String,
    pub name: String,
    pub prompt: String,
    pub schedule: Schedule,
    /// `local` (default), `telegram` or `none`.
    #[serde(default = "default_deliver")]
    pub deliver: String,
    /// Telegram chat for delivery; `None` falls back to the configured owner.
    #[serde(default)]
    pub chat_id: Option<i64>,
    /// Optional dedicated session id; defaults to `automation:{id}`.
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub next_run_at: Option<i64>,
    #[serde(default)]
    pub last_run_at: Option<i64>,
    #[serde(default)]
    pub last_status: Option<String>,
    #[serde(default)]
    pub last_result: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

fn default_deliver() -> String {
    "local".into()
}

fn default_enabled() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct AutomationFile {
    automations: Vec<Automation>,
}

#[derive(Clone)]
pub struct AutomationStore {
    path: PathBuf,
    inner: Arc<Mutex<AutomationFile>>,
}

impl AutomationStore {
    pub fn load(path: PathBuf) -> Result<Self> {
        let file = if path.exists() {
            let raw = fs::read(&path)
                .with_context(|| format!("failed to read automations file {}", path.display()))?;
            serde_json::from_slice(&raw)
                .with_context(|| format!("failed to parse automations file {}", path.display()))?
        } else {
            AutomationFile::default()
        };
        Ok(Self {
            path,
            inner: Arc::new(Mutex::new(file)),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn save(&self, file: &AutomationFile) -> Result<()> {
        let data = serde_json::to_vec_pretty(file).context("failed to serialize automations")?;
        write_atomic(&self.path, &data)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add(
        &self,
        name: &str,
        prompt: &str,
        schedule: Schedule,
        deliver: &str,
        chat_id: Option<i64>,
        session_id: Option<String>,
    ) -> Result<Automation> {
        let name = name.trim();
        let prompt = prompt.trim();
        if name.is_empty() {
            bail!("automation name must not be empty");
        }
        if prompt.is_empty() {
            bail!("automation prompt must not be empty");
        }
        let deliver = normalize_deliver(deliver)?;
        let now = Utc::now().timestamp();
        let next_run_at = schedule
            .next_after(now)?
            .context("the scheduled time is already in the past")?;
        let now_text = Utc::now().to_rfc3339();
        let automation = Automation {
            id: format!("auto_{}", &Uuid::new_v4().simple().to_string()[..12]),
            name: name.to_string(),
            prompt: prompt.to_string(),
            schedule,
            deliver,
            chat_id,
            session_id: session_id
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            enabled: true,
            next_run_at: Some(next_run_at),
            last_run_at: None,
            last_status: None,
            last_result: None,
            created_at: now_text.clone(),
            updated_at: now_text,
        };
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.automations.push(automation.clone());
        self.save(&guard)?;
        Ok(automation)
    }

    pub fn list(&self) -> Vec<Automation> {
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut items = guard.automations.clone();
        items.sort_by_key(|item| {
            (
                item.next_run_at.unwrap_or(i64::MAX),
                item.created_at.clone(),
            )
        });
        items
    }

    pub fn get(&self, id: &str) -> Option<Automation> {
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.automations.iter().find(|item| item.id == id).cloned()
    }

    pub fn delete(&self, id: &str) -> Result<bool> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let before = guard.automations.len();
        guard.automations.retain(|item| item.id != id);
        let removed = guard.automations.len() != before;
        if removed {
            self.save(&guard)?;
        }
        Ok(removed)
    }

    pub fn set_enabled(&self, id: &str, enabled: bool) -> Result<Automation> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let now = Utc::now().timestamp();
        let item = guard
            .automations
            .iter_mut()
            .find(|item| item.id == id)
            .with_context(|| format!("automation `{id}` not found"))?;
        if enabled {
            item.next_run_at = item.schedule.next_after(now)?;
            if item.next_run_at.is_none() {
                bail!("automation schedule has no future run");
            }
        }
        item.enabled = enabled;
        item.updated_at = Utc::now().to_rfc3339();
        let updated = item.clone();
        self.save(&guard)?;
        Ok(updated)
    }

    pub fn due(&self, now: i64) -> Vec<Automation> {
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard
            .automations
            .iter()
            .filter(|item| item.enabled && item.next_run_at.map(|at| at <= now).unwrap_or(false))
            .cloned()
            .collect()
    }

    /// Record a run and advance `next_run_at`. One-shot schedules are disabled.
    pub fn mark_run(
        &self,
        id: &str,
        now: i64,
        next_run_at: Option<i64>,
        status: &str,
        result: &str,
    ) -> Result<Option<Automation>> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(item) = guard.automations.iter_mut().find(|item| item.id == id) else {
            return Ok(None);
        };
        item.last_run_at = Some(now);
        item.last_status = Some(status.to_string());
        item.last_result = Some(result.chars().take(8000).collect());
        item.next_run_at = next_run_at;
        if next_run_at.is_none() {
            item.enabled = false;
        }
        item.updated_at = Utc::now().to_rfc3339();
        let updated = item.clone();
        self.save(&guard)?;
        Ok(Some(updated))
    }
}

fn normalize_deliver(deliver: &str) -> Result<String> {
    let deliver = deliver.trim().to_ascii_lowercase();
    match deliver.as_str() {
        "" | "local" => Ok("local".into()),
        "telegram" | "none" => Ok(deliver),
        other => bail!("unknown delivery target '{other}' (expected local, telegram or none)"),
    }
}

pub fn parse_datetime(value: &str) -> Result<i64> {
    let value = value.trim();
    if let Ok(dt) = DateTime::parse_from_rfc3339(value) {
        return Ok(dt.with_timezone(&Utc).timestamp());
    }
    for format in ["%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M", "%Y-%m-%dT%H:%M:%S"] {
        if let Ok(naive) = NaiveDateTime::parse_from_str(value, format) {
            return Ok(Utc.from_utc_datetime(&naive).timestamp());
        }
    }
    if let Ok(date) = NaiveDate::parse_from_str(value, "%Y-%m-%d") {
        return Ok(Utc
            .from_utc_datetime(&date.and_hms_opt(0, 0, 0).context("invalid date")?)
            .timestamp());
    }
    bail!("cannot parse time '{value}' (use RFC 3339, `YYYY-MM-DD HH:MM` or `YYYY-MM-DD`)")
}

fn next_daily(at: &str, now: i64) -> Result<i64> {
    let time = NaiveTime::parse_from_str(at.trim(), "%H:%M")
        .with_context(|| format!("invalid daily time '{at}' (expected HH:MM)"))?;
    let now_dt = Utc
        .timestamp_opt(now, 0)
        .single()
        .context("invalid current timestamp")?;
    let mut date = now_dt.date_naive();
    for _ in 0..3 {
        let candidate = Utc.from_utc_datetime(&date.and_time(time)).timestamp();
        if candidate > now {
            return Ok(candidate);
        }
        date = date
            .succ_opt()
            .context("date overflow while computing next daily run")?;
    }
    bail!("failed to compute next daily run")
}

struct CronSpec {
    minutes: Vec<u32>,
    hours: Vec<u32>,
    doms: Vec<u32>,
    months: Vec<u32>,
    dows: Vec<u32>,
    dom_wildcard: bool,
    dow_wildcard: bool,
}

fn parse_cron_field(field: &str, min: u32, max: u32) -> Result<(Vec<u32>, bool)> {
    let field = field.trim();
    if field.is_empty() {
        bail!("empty cron field");
    }
    let mut values = BTreeSet::new();
    let wildcard = field.starts_with('*');
    for part in field.split(',') {
        let (range_part, step) = match part.split_once('/') {
            Some((range, step)) => {
                let step: u32 = step
                    .parse()
                    .with_context(|| format!("invalid cron step '{step}'"))?;
                if step == 0 {
                    bail!("cron step must be greater than zero");
                }
                (range, step)
            }
            None => (part, 1),
        };
        let (start, end) = if range_part == "*" {
            (min, max)
        } else if let Some((a, b)) = range_part.split_once('-') {
            let a: u32 = a
                .parse()
                .with_context(|| format!("invalid cron range '{part}'"))?;
            let b: u32 = b
                .parse()
                .with_context(|| format!("invalid cron range '{part}'"))?;
            (a, b)
        } else {
            let value: u32 = range_part
                .parse()
                .with_context(|| format!("invalid cron value '{part}'"))?;
            // A single value with a step means "from value to max".
            let end = if part.contains('/') { max } else { value };
            (value, end)
        };
        if start < min || end > max || start > end {
            bail!("cron field '{field}' is out of range {min}..={max}");
        }
        let mut value = start;
        while value <= end {
            values.insert(value);
            value = value.saturating_add(step);
            if value == u32::MAX {
                break;
            }
        }
    }
    if values.is_empty() {
        bail!("cron field '{field}' matches no values");
    }
    Ok((values.into_iter().collect(), wildcard))
}

fn parse_cron(expr: &str) -> Result<CronSpec> {
    let fields: Vec<&str> = expr.split_whitespace().collect();
    if fields.len() != 5 {
        bail!("cron expression must have exactly 5 fields (minute hour day month weekday)");
    }
    let (minutes, _) = parse_cron_field(fields[0], 0, 59)?;
    let (hours, _) = parse_cron_field(fields[1], 0, 23)?;
    let (doms, dom_wildcard) = parse_cron_field(fields[2], 1, 31)?;
    let (months, _) = parse_cron_field(fields[3], 1, 12)?;
    let (mut dows, dow_wildcard) = parse_cron_field(fields[4], 0, 7)?;
    // Sunday is both 0 and 7.
    if dows.contains(&7) {
        dows.retain(|v| *v != 7);
        if !dows.contains(&0) {
            dows.push(0);
        }
    }
    Ok(CronSpec {
        minutes,
        hours,
        doms,
        months,
        dows,
        dom_wildcard,
        dow_wildcard,
    })
}

fn cron_day_matches(spec: &CronSpec, date: NaiveDate) -> bool {
    let dom_match = spec.doms.contains(&date.day());
    // chrono weekday: Mon=0..Sun=6; cron: Sun=0..Sat=6.
    let dow = date.weekday().num_days_from_sunday();
    let dow_match = spec.dows.contains(&dow);
    if spec.dom_wildcard && spec.dow_wildcard {
        true
    } else if spec.dom_wildcard {
        dow_match
    } else if spec.dow_wildcard {
        dom_match
    } else {
        dom_match || dow_match
    }
}

fn next_cron(expr: &str, now: i64) -> Result<i64> {
    let spec = parse_cron(expr)?;
    let now_dt = Utc
        .timestamp_opt(now, 0)
        .single()
        .context("invalid current timestamp")?;
    let mut date = now_dt.date_naive();
    // Ten years covers leap-day schedules and similar sparse expressions.
    for _ in 0..=3660 {
        if spec.months.contains(&date.month()) && cron_day_matches(&spec, date) {
            for hour in &spec.hours {
                for minute in &spec.minutes {
                    let candidate = Utc
                        .from_utc_datetime(
                            &date
                                .and_hms_opt(*hour, *minute, 0)
                                .context("invalid cron time")?,
                        )
                        .timestamp();
                    if candidate > now {
                        return Ok(candidate);
                    }
                }
            }
        }
        date = date
            .succ_opt()
            .context("date overflow while computing cron run")?;
    }
    bail!("cron expression '{expr}' has no matching time in the next 10 years")
}

/// Add a small human-friendly duration suffix to a timestamp for display.
pub fn format_ts(ts: i64) -> String {
    Utc.timestamp_opt(ts, 0)
        .single()
        .map(|dt| dt.to_rfc3339())
        .unwrap_or_else(|| ts.to_string())
}

/// Helper used by tests and tools to validate a schedule without storing it.
pub fn validate_schedule(schedule: &Schedule) -> Result<()> {
    match schedule {
        Schedule::Once { at } => parse_datetime(at).map(|_| ()),
        Schedule::Every { seconds } => {
            if *seconds == 0 {
                bail!("interval must be at least 1 second");
            }
            Ok(())
        }
        Schedule::Daily { at } => NaiveTime::parse_from_str(at.trim(), "%H:%M")
            .with_context(|| format!("invalid daily time '{at}' (expected HH:MM)"))
            .map(|_| ()),
        Schedule::Cron { expr } => parse_cron(expr).map(|_| ()),
    }
}

/// Small helper to ensure `Duration` stays used on all platforms/features.
pub fn add_seconds(now: i64, seconds: i64) -> i64 {
    let _ = Duration::seconds(0);
    now.saturating_add(seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_once_and_daily_schedules() {
        let now = 1_700_000_000;
        assert_eq!(
            Schedule::Every { seconds: 60 }.next_after(now).unwrap(),
            Some(now + 60)
        );
        let future = format_ts(now + 100);
        assert_eq!(
            Schedule::Once { at: future }.next_after(now).unwrap(),
            Some(now + 100)
        );
        assert_eq!(
            Schedule::Once { at: format_ts(now) }
                .next_after(now)
                .unwrap(),
            None
        );
        let daily = Schedule::Daily { at: "09:30".into() }
            .next_after(now)
            .unwrap();
        assert!(daily.unwrap() > now);
    }

    #[test]
    fn cron_supports_steps_lists_ranges_and_weekdays() {
        // 2023-11-14 22:13:20 UTC (Tuesday).
        let now = 1_700_000_000;
        let next = next_cron("*/5 * * * *", now).unwrap();
        assert_eq!(next % 300, 0);
        assert!(next > now && next - now <= 300);
        let next = next_cron("30 9 * * 1-5", now).unwrap();
        assert_eq!(next, parse_datetime("2023-11-15 09:30").unwrap());
        let next = next_cron("0 0 1 1 *", now).unwrap();
        assert_eq!(next, parse_datetime("2024-01-01 00:00").unwrap());
        assert!(next_cron("bad expr", now).is_err());
    }

    #[test]
    fn automation_store_runs_due_once_and_disables() {
        let dir = tempfile::tempdir().unwrap();
        let store = AutomationStore::load(dir.path().join("automations.json")).unwrap();
        let item = store
            .add(
                "ping",
                "Say ping",
                Schedule::Every { seconds: 60 },
                "local",
                None,
                None,
            )
            .unwrap();
        assert!(store.due(Utc::now().timestamp()).is_empty());
        let due = store.due(item.next_run_at.unwrap() + 1);
        assert_eq!(due.len(), 1);
        let updated = store
            .mark_run(&item.id, 100, Some(160), "ok", "result")
            .unwrap()
            .unwrap();
        assert_eq!(updated.next_run_at, Some(160));
        assert_eq!(updated.last_result.as_deref(), Some("result"));
        let once = store
            .add(
                "once",
                "one shot",
                Schedule::Once {
                    at: format_ts(Utc::now().timestamp() + 3600),
                },
                "none",
                None,
                None,
            )
            .unwrap();
        let updated = store
            .mark_run(&once.id, 100, None, "ok", "done")
            .unwrap()
            .unwrap();
        assert!(!updated.enabled);
        assert!(updated.next_run_at.is_none());
    }
}
