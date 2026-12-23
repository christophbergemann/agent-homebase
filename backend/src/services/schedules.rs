use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Days, Local, LocalResult, NaiveTime, SecondsFormat, TimeZone, Utc};
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::models::{ScheduledTaskDto, ScheduledTaskInput, ScheduledTaskListDto, ScheduledTaskRow};
use crate::repo;
use crate::services::sessions::SessionService;
use crate::services::skills::SkillService;
use crate::services::telegram::TelegramService;

const MAX_NAME_CHARS: usize = 120;
const MAX_PROMPT_CHARS: usize = 20_000;
const MAX_FOCUS_CHARS: usize = 500;
const MIN_INTERVAL_MINUTES: i64 = 5;
const MAX_INTERVAL_MINUTES: i64 = 7 * 24 * 60;

pub struct ScheduleService {
    pool: SqlitePool,
    sessions: Arc<SessionService>,
    skills: Arc<SkillService>,
    telegram: Arc<TelegramService>,
}

impl ScheduleService {
    pub fn new(
        pool: SqlitePool,
        sessions: Arc<SessionService>,
        skills: Arc<SkillService>,
        telegram: Arc<TelegramService>,
    ) -> Arc<Self> {
        Arc::new(Self {
            pool,
            sessions,
            skills,
            telegram,
        })
    }

    pub async fn list(&self) -> AppResult<ScheduledTaskListDto> {
        let rows = repo::list_scheduled_tasks(&self.pool).await?;
        Ok(ScheduledTaskListDto {
            items: rows.iter().map(ScheduledTaskDto::from).collect(),
        })
    }

    pub async fn create(&self, input: ScheduledTaskInput) -> AppResult<ScheduledTaskDto> {
        let validated = self.validate(input)?;
        let now = Utc::now();
        let next_run_at = if validated.enabled {
            Some(next_run_at(
                &validated.schedule_kind,
                validated.interval_minutes,
                validated.at_time.as_deref(),
                now,
            )?)
        } else {
            None
        };
        let row = ScheduledTaskRow {
            id: Uuid::new_v4().to_string(),
            name: validated.name,
            prompt: validated.prompt,
            skills: serde_json::to_string(&validated.skills)
                .map_err(|error| AppError::internal(error.to_string()))?,
            schedule_kind: validated.schedule_kind,
            interval_minutes: validated.interval_minutes,
            at_time: validated.at_time,
            enabled: i64::from(validated.enabled),
            telegram_mode: validated.telegram_mode,
            telegram_focus: validated.telegram_focus,
            session_id: None,
            next_run_at,
            last_run_at: None,
            last_error: None,
            last_status: None,
            created_at: rfc3339(now),
            updated_at: rfc3339(now),
        };
        repo::insert_scheduled_task(&self.pool, &row).await?;
        let stored = repo::get_scheduled_task(&self.pool, &row.id)
            .await?
            .ok_or_else(|| AppError::internal("created schedule could not be read"))?;
        Ok(ScheduledTaskDto::from(&stored))
    }

    pub async fn update(&self, id: &str, input: ScheduledTaskInput) -> AppResult<ScheduledTaskDto> {
        let existing = repo::get_scheduled_task(&self.pool, id)
            .await?
            .ok_or_else(|| AppError::not_found(format!("scheduled task {id} not found")))?;
        let validated = self.validate(input)?;
        let schedule_changed = existing.schedule_kind != validated.schedule_kind
            || existing.interval_minutes != validated.interval_minutes
            || existing.at_time != validated.at_time
            || (existing.enabled != 0) != validated.enabled;
        let now = Utc::now();
        let next_run_at = if !validated.enabled {
            None
        } else if schedule_changed || existing.next_run_at.is_none() {
            Some(next_run_at(
                &validated.schedule_kind,
                validated.interval_minutes,
                validated.at_time.as_deref(),
                now,
            )?)
        } else {
            existing.next_run_at.clone()
        };
        let skills_json = serde_json::to_string(&validated.skills)
            .map_err(|error| AppError::internal(error.to_string()))?;

        if let Some(session_id) = &existing.session_id {
            repo::update_session_origin_skills_title(
                &self.pool,
                session_id,
                "scheduled",
                &skills_json,
                &validated.name,
                &rfc3339(now),
            )
            .await?;
        }

        let row = ScheduledTaskRow {
            id: existing.id,
            name: validated.name,
            prompt: validated.prompt,
            skills: skills_json,
            schedule_kind: validated.schedule_kind,
            interval_minutes: validated.interval_minutes,
            at_time: validated.at_time,
            enabled: i64::from(validated.enabled),
            telegram_mode: validated.telegram_mode,
            telegram_focus: validated.telegram_focus,
            session_id: existing.session_id,
            next_run_at,
            last_run_at: existing.last_run_at,
            last_error: existing.last_error,
            last_status: existing.last_status,
            created_at: existing.created_at,
            updated_at: rfc3339(now),
        };
        if !repo::update_scheduled_task(&self.pool, &row).await? {
            return Err(AppError::not_found(format!(
                "scheduled task {id} not found"
            )));
        }
        let stored = repo::get_scheduled_task(&self.pool, id)
            .await?
            .ok_or_else(|| AppError::internal("updated schedule could not be read"))?;
        Ok(ScheduledTaskDto::from(&stored))
    }

    pub async fn delete(&self, id: &str) -> AppResult<()> {
        let existing = repo::get_scheduled_task(&self.pool, id)
            .await?
            .ok_or_else(|| AppError::not_found(format!("scheduled task {id} not found")))?;
        if let Some(session_id) = &existing.session_id {
            let now = rfc3339(Utc::now());
            repo::update_session_origin_skills_title(
                &self.pool,
                session_id,
                "user",
                &existing.skills,
                &existing.name,
                &now,
            )
            .await?;
        }
        if !repo::delete_scheduled_task(&self.pool, id).await? {
            return Err(AppError::not_found(format!(
                "scheduled task {id} not found"
            )));
        }
        Ok(())
    }

    pub async fn run_now(&self, id: &str) -> AppResult<crate::models::RunDto> {
        let row = repo::get_scheduled_task(&self.pool, id)
            .await?
            .ok_or_else(|| AppError::not_found(format!("scheduled task {id} not found")))?;
        self.trigger(row, true).await
    }

    pub fn start(self: &Arc<Self>) {
        let this = Arc::clone(self);
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(5)).await;
            loop {
                if let Err(error) = this.tick().await {
                    tracing::warn!(%error, "scheduled task tick failed");
                }
                tokio::time::sleep(Duration::from_secs(30)).await;
            }
        });
    }

    async fn tick(&self) -> AppResult<()> {
        let now = Utc::now();
        let due = repo::list_due_scheduled_tasks(&self.pool, &rfc3339(now)).await?;
        for row in due {
            let id = row.id.clone();
            let schedule_kind = row.schedule_kind.clone();
            let interval_minutes = row.interval_minutes;
            let at_time = row.at_time.clone();
            if let Err(error) = self.trigger(row, false).await {
                tracing::warn!(schedule = %id, %error, "scheduled task did not start");
                if let Some(mut current) = repo::get_scheduled_task(&self.pool, &id).await? {
                    current.next_run_at =
                        next_run_at(&schedule_kind, interval_minutes, at_time.as_deref(), now).ok();
                    current.last_error = Some(error.to_string());
                    current.updated_at = rfc3339(now);
                    repo::update_scheduled_task(&self.pool, &current).await?;
                }
            }
        }
        Ok(())
    }

    async fn trigger(
        &self,
        mut row: ScheduledTaskRow,
        manual: bool,
    ) -> AppResult<crate::models::RunDto> {
        let session_id = self.ensure_session(&mut row).await?;
        if repo::session_has_active_turns(&self.pool, &session_id).await? {
            return Err(AppError::conflict(
                "the scheduled task already has an active turn",
            ));
        }
        if row.telegram_mode == "important" {
            tracing::debug!(
                schedule = %row.id,
                "important-update Telegram instructions are included in the prompt"
            );
        }
        let telegram_ready =
            row.telegram_mode == "important" && self.telegram.resolved().await.is_ok();
        let now = Utc::now();
        let prompt = format!(
            "{}\n\nCurrent run time: {} (UTC).",
            compose_prompt(&row, telegram_ready),
            rfc3339(now)
        );
        let run = self
            .sessions
            .append_scheduled_turn(&session_id, prompt, &row.id)
            .await?;
        row.last_run_at = Some(rfc3339(now));
        row.last_error = None;
        if !manual {
            row.next_run_at = Some(next_run_at(
                &row.schedule_kind,
                row.interval_minutes,
                row.at_time.as_deref(),
                now,
            )?);
        }
        row.updated_at = rfc3339(now);
        repo::update_scheduled_task(&self.pool, &row).await?;
        Ok(run)
    }

    async fn ensure_session(&self, row: &mut ScheduledTaskRow) -> AppResult<String> {
        if let Some(session_id) = &row.session_id {
            if repo::get_session(&self.pool, session_id).await?.is_some() {
                return Ok(session_id.clone());
            }
        }
        let skills = crate::models::parse_skill_list(&row.skills);
        let session = self
            .sessions
            .create_with_origin(Some(row.name.clone()), Some(skills), None, "scheduled")
            .await?;
        row.session_id = Some(session.id.clone());
        row.updated_at = rfc3339(Utc::now());
        repo::update_scheduled_task(&self.pool, row).await?;
        Ok(session.id)
    }

    fn validate(&self, input: ScheduledTaskInput) -> AppResult<ValidatedSchedule> {
        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err(AppError::bad_request("schedule name must not be empty"));
        }
        if name.chars().count() > MAX_NAME_CHARS {
            return Err(AppError::bad_request(format!(
                "schedule name must be at most {MAX_NAME_CHARS} characters"
            )));
        }
        let prompt = input.prompt.trim().to_string();
        if prompt.is_empty() {
            return Err(AppError::bad_request("schedule prompt must not be empty"));
        }
        if prompt.chars().count() > MAX_PROMPT_CHARS {
            return Err(AppError::bad_request(format!(
                "schedule prompt must be at most {MAX_PROMPT_CHARS} characters"
            )));
        }
        let skills = self.skills.validate_selection(input.skills)?;

        let schedule_kind = input.schedule_kind.trim().to_string();
        let (interval_minutes, at_time) = match schedule_kind.as_str() {
            "interval" => {
                let minutes = input.interval_minutes.ok_or_else(|| {
                    AppError::bad_request("interval_minutes is required for an interval schedule")
                })?;
                if !(MIN_INTERVAL_MINUTES..=MAX_INTERVAL_MINUTES).contains(&minutes) {
                    return Err(AppError::bad_request(format!(
                        "interval must be between {MIN_INTERVAL_MINUTES} and {MAX_INTERVAL_MINUTES} minutes"
                    )));
                }
                (Some(minutes), None)
            }
            "daily" => {
                let at_time = input
                    .at_time
                    .as_deref()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .ok_or_else(|| {
                        AppError::bad_request("at_time is required for a daily schedule")
                    })?;
                NaiveTime::parse_from_str(at_time, "%H:%M")
                    .map_err(|_| AppError::bad_request("at_time must use 24-hour HH:MM format"))?;
                (None, Some(at_time.to_string()))
            }
            _ => {
                return Err(AppError::bad_request(
                    "schedule_kind must be 'interval' or 'daily'",
                ))
            }
        };

        let telegram_mode = input
            .telegram_mode
            .unwrap_or_else(|| "off".to_string())
            .trim()
            .to_string();
        if !matches!(telegram_mode.as_str(), "off" | "always" | "important") {
            return Err(AppError::bad_request(
                "telegram_mode must be 'off', 'always', or 'important'",
            ));
        }
        let telegram_focus = input.telegram_focus.unwrap_or_default().trim().to_string();
        if telegram_focus.chars().count() > MAX_FOCUS_CHARS {
            return Err(AppError::bad_request(format!(
                "telegram focus must be at most {MAX_FOCUS_CHARS} characters"
            )));
        }
        if telegram_mode == "important" && telegram_focus.is_empty() {
            return Err(AppError::bad_request(
                "describe what counts as an important update for Telegram",
            ));
        }

        Ok(ValidatedSchedule {
            name,
            prompt,
            skills,
            schedule_kind,
            interval_minutes,
            at_time,
            enabled: input.enabled.unwrap_or(true),
            telegram_mode,
            telegram_focus,
        })
    }
}

struct ValidatedSchedule {
    name: String,
    prompt: String,
    skills: Vec<String>,
    schedule_kind: String,
    interval_minutes: Option<i64>,
    at_time: Option<String>,
    enabled: bool,
    telegram_mode: String,
    telegram_focus: String,
}

fn compose_prompt(row: &ScheduledTaskRow, telegram_ready: bool) -> String {
    if row.telegram_mode != "important" {
        return row.prompt.clone();
    }
    let instruction = if telegram_ready {
        format!(
            "If it qualifies, run:\nprintf '%s' \"your concise message\" | node /opt/homebase/telegram/send.mjs\n\nIf nothing important happened, do not send a message."
        )
    } else {
        "Telegram is not configured for this run, so skip notifications.".to_string()
    };
    format!(
        "{}\n\n---\nNotification policy: send the user one Telegram message only if this run produced an important update according to:\n{}\n\n{}",
        row.prompt.trim(),
        row.telegram_focus.trim(),
        instruction
    )
}

fn next_run_at(
    kind: &str,
    interval_minutes: Option<i64>,
    at_time: Option<&str>,
    now: DateTime<Utc>,
) -> AppResult<String> {
    match kind {
        "interval" => {
            let minutes = interval_minutes.unwrap_or(60).max(1);
            Ok(rfc3339(now + chrono::Duration::minutes(minutes)))
        }
        "daily" => {
            let time = NaiveTime::parse_from_str(at_time.unwrap_or("09:00"), "%H:%M")
                .map_err(|_| AppError::bad_request("at_time must use 24-hour HH:MM format"))?;
            let now_local = now.with_timezone(&Local);
            let mut date = now_local.date_naive();
            for _ in 0..3 {
                if let Some(candidate) = resolve_local(date.and_time(time)) {
                    if candidate > now_local {
                        return Ok(rfc3339(candidate.with_timezone(&Utc)));
                    }
                }
                date = date + Days::new(1);
            }
            Err(AppError::internal(
                "could not compute the next daily occurrence",
            ))
        }
        _ => Err(AppError::bad_request(
            "schedule_kind must be 'interval' or 'daily'",
        )),
    }
}

fn resolve_local(naive: chrono::NaiveDateTime) -> Option<DateTime<Local>> {
    match Local.from_local_datetime(&naive) {
        LocalResult::Single(value) => Some(value),
        LocalResult::Ambiguous(first, second) => Some(first.min(second)),
        LocalResult::None => None,
    }
}

fn rfc3339(now: DateTime<Utc>) -> String {
    now.to_rfc3339_opts(SecondsFormat::Secs, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn adds_the_interval_to_the_current_time() {
        let now = Utc.with_ymd_and_hms(2026, 12, 2, 12, 0, 0).unwrap();
        assert_eq!(
            next_run_at("interval", Some(90), None, now).unwrap(),
            "2026-12-02T13:30:00Z"
        );
    }

    #[test]
    fn daily_schedule_is_in_the_future() {
        let now = Utc::now();
        let next = next_run_at("daily", None, Some("09:30"), now).unwrap();
        let parsed = DateTime::parse_from_rfc3339(&next)
            .unwrap()
            .with_timezone(&Utc);
        assert!(parsed > now);
    }
}
