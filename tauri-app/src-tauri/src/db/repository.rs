/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 *
 * Tomato is free software: you can redistribute it and/or modify it under the terms of the GNU
 * General Public License as published by the Free Software Foundation, either version 3 of the
 * License, or (at your option) any later version.
 *
 * Tomato is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even
 * the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU General
 * Public License for more details.
 *
 * You should have received a copy of the GNU General Public License along with Tomato.
 * If not, see <https://www.gnu.org/licenses/>.
 */

use std::collections::BTreeMap;
use std::time::Duration;

use chrono::{Datelike, Local, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

use crate::engine::types::TopicTimerConfig;

use super::{DbCommand, SqliteEnginePersistence};

/// Explicit distinction between deterministic domain/constraint rejections (which definitely did
/// not commit) and ambiguous transport/worker failures (timeout, dropped reply, unexpected worker
/// termination) where the SQLite worker may or may not have committed the transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomainWriteError {
    Deterministic(String),
    Ambiguous(String),
}

impl DomainWriteError {
    pub fn into_message(self) -> String {
        match self {
            DomainWriteError::Deterministic(m) | DomainWriteError::Ambiguous(m) => m,
        }
    }

    pub fn is_ambiguous(&self) -> bool {
        matches!(self, DomainWriteError::Ambiguous(_))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopicRecord {
    pub id: i64,
    pub name: String,
    pub color_hex: String,
    pub shape: String,
    pub focus_time_ms: u64,
    pub short_break_time_ms: u64,
    pub long_break_time_ms: u64,
    pub session_length: u32,
    pub autostart_next_session: bool,
    pub dnd_enabled: bool,
}

impl TopicRecord {
    pub fn to_timer_config(&self) -> TopicTimerConfig {
        TopicTimerConfig {
            id: self.id,
            name: self.name.clone(),
            focus_time_ms: self.focus_time_ms,
            short_break_time_ms: self.short_break_time_ms,
            long_break_time_ms: self.long_break_time_ms,
            session_length: self.session_length,
            autostart_next_session: self.autostart_next_session,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopicUpsertInput {
    pub name: String,
    pub color_hex: String,
    pub shape: String,
    pub focus_time_ms: u64,
    pub short_break_time_ms: u64,
    pub long_break_time_ms: u64,
    pub session_length: u32,
    pub autostart_next_session: bool,
    pub dnd_enabled: bool,
}

impl TopicUpsertInput {
    pub fn validate(&self) -> Result<TopicUpsertInput, String> {
        let name = self.name.trim().to_string();
        if name.is_empty() {
            return Err("Topic name cannot be empty".to_string());
        }

        let color_hex = self.color_hex.trim().to_string();
        let valid_hex = color_hex.len() == 7
            && color_hex.starts_with('#')
            && color_hex[1..].bytes().all(|b| b.is_ascii_hexdigit());
        if !valid_hex {
            return Err(format!(
                "Topic color_hex '{color_hex}' must match #RRGGBB format"
            ));
        }

        let shape = self.shape.trim().to_string();
        if shape.is_empty() {
            return Err("Topic shape cannot be empty".to_string());
        }

        for (label, value) in [
            ("focus_time_ms", self.focus_time_ms),
            ("short_break_time_ms", self.short_break_time_ms),
            ("long_break_time_ms", self.long_break_time_ms),
        ] {
            if value < 1_000 {
                return Err(format!("Topic {label} ({value}) must be >= 1000 ms"));
            }
            i64::try_from(value)
                .map_err(|_| format!("Topic {label} ({value}) exceeds SQLite i64::MAX"))?;
        }

        if self.session_length < 1 {
            return Err("Topic session_length must be >= 1".to_string());
        }

        Ok(TopicUpsertInput {
            name,
            color_hex,
            shape,
            focus_time_ms: self.focus_time_ms,
            short_break_time_ms: self.short_break_time_ms,
            long_break_time_ms: self.long_break_time_ms,
            session_length: self.session_length,
            autostart_next_session: self.autostart_next_session,
            dnd_enabled: self.dnd_enabled,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatsPeriod {
    Day,
    Week,
    Month,
    Year,
}

/// Computes the closed inclusive `[start_date, end_date]` bounds for a `StatsPeriod`
/// relative to `reference_date` (local calendar date):
/// - `Day`: `[d, d]`
/// - `Week`: ISO week Monday..Sunday containing `d`
/// - `Month`: 1st..last day of `d`'s calendar month
/// - `Year`: Jan 1..Dec 31 of `d`'s calendar year
pub fn resolve_period_bounds(
    period: StatsPeriod,
    reference_date: NaiveDate,
) -> (NaiveDate, NaiveDate) {
    match period {
        StatsPeriod::Day => (reference_date, reference_date),
        StatsPeriod::Week => {
            let week = reference_date.week(Weekday::Mon);
            (week.first_day(), week.last_day())
        }
        StatsPeriod::Month => {
            let start = NaiveDate::from_ymd_opt(reference_date.year(), reference_date.month(), 1)
                .expect("day 1 is always valid");
            let next_month = if reference_date.month() == 12 {
                NaiveDate::from_ymd_opt(reference_date.year() + 1, 1, 1)
            } else {
                NaiveDate::from_ymd_opt(reference_date.year(), reference_date.month() + 1, 1)
            }
            .expect("next month day 1 is valid");
            let end = next_month
                .pred_opt()
                .expect("previous day of month 1 is valid");
            (start, end)
        }
        StatsPeriod::Year => {
            let start = NaiveDate::from_ymd_opt(reference_date.year(), 1, 1)
                .expect("Jan 1 is always valid");
            let end = NaiveDate::from_ymd_opt(reference_date.year(), 12, 31)
                .expect("Dec 31 is always valid");
            (start, end)
        }
    }
}

pub fn parse_canonical_date(raw: &str, field: &str) -> Result<NaiveDate, String> {
    if raw.len() != 10 {
        return Err(format!(
            "Invalid {field} '{raw}': expected canonical YYYY-MM-DD"
        ));
    }
    NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .map_err(|_| format!("Invalid {field} '{raw}': expected canonical YYYY-MM-DD"))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyStatAggregate {
    pub date: String,
    pub focus_time_q1_ms: u64,
    pub focus_time_q2_ms: u64,
    pub focus_time_q3_ms: u64,
    pub focus_time_q4_ms: u64,
    pub total_focus_time_ms: u64,
    pub break_time_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsSummary {
    pub start_date: String,
    pub end_date: String,
    pub topic_id: Option<i64>,
    pub focus_time_q1_ms: u64,
    pub focus_time_q2_ms: u64,
    pub focus_time_q3_ms: u64,
    pub focus_time_q4_ms: u64,
    pub total_focus_time_ms: u64,
    pub break_time_ms: u64,
    pub active_days: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsRangeResult {
    pub summary: StatsSummary,
    pub daily: Vec<DailyStatAggregate>,
}

/// Persisted configuration for the independent floating transparent widget (S4.2),
/// backed by the `widget_settings` table created in schema v1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetSettingsRecord {
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub monitor_id: Option<String>,
    pub width: u32,
    pub height: u32,
    pub size_preset: String,
    pub position_preset: String,
    pub always_on_top: bool,
    pub click_through: bool,
    pub mode: String,
    pub visible: bool,
}

impl Default for WidgetSettingsRecord {
    fn default() -> Self {
        Self {
            x: None,
            y: None,
            monitor_id: None,
            width: 280,
            height: 140,
            size_preset: "medium".to_string(),
            position_preset: "top_right".to_string(),
            always_on_top: true,
            click_through: false,
            mode: "edit".to_string(),
            visible: false,
        }
    }
}

impl WidgetSettingsRecord {
    pub fn validate(&self) -> Result<Self, String> {
        let size_preset = match self.size_preset.as_str() {
            "small" | "medium" | "large" | "custom" => self.size_preset.clone(),
            other => {
                return Err(format!("Invalid widget size_preset '{other}'"));
            }
        };
        let position_preset = match self.position_preset.as_str() {
            "top_right" | "top_left" | "bottom_right" | "bottom_left" | "custom" => {
                self.position_preset.clone()
            }
            other => {
                return Err(format!("Invalid widget position_preset '{other}'"));
            }
        };
        let mode = match self.mode.as_str() {
            "edit" | "presentation" => self.mode.clone(),
            other => {
                return Err(format!("Invalid widget mode '{other}'"));
            }
        };
        let width = self.width.clamp(160, 1200);
        let height = self.height.clamp(80, 800);
        Ok(Self {
            x: self.x,
            y: self.y,
            monitor_id: self.monitor_id.clone(),
            width,
            height,
            size_preset,
            position_preset,
            always_on_top: self.always_on_top,
            click_through: self.click_through,
            mode,
            visible: self.visible,
        })
    }
}

/// Domain repository sharing the single dedicated `tomato-sqlite-worker` channel.
/// Handles Topics, Preferences, and Statistics without ever exposing `rusqlite::Connection`.
#[derive(Clone)]
pub struct SqliteDomainRepository {
    tx: mpsc::Sender<DbCommand>,
    op_timeout: Duration,
}

impl SqliteDomainRepository {
    pub(crate) fn new(tx: mpsc::Sender<DbCommand>, op_timeout: Duration) -> Self {
        Self { tx, op_timeout }
    }

    pub async fn list_topics(&self) -> Result<Vec<TopicRecord>, String> {
        SqliteEnginePersistence::execute(self.tx.clone(), self.op_timeout, |reply| {
            DbCommand::ListTopics { reply }
        })
        .await
    }

    pub async fn get_topic(&self, topic_id: i64) -> Result<Option<TopicRecord>, String> {
        SqliteEnginePersistence::execute(self.tx.clone(), self.op_timeout, |reply| {
            DbCommand::GetTopic { topic_id, reply }
        })
        .await
    }

    pub async fn create_topic(&self, input: TopicUpsertInput) -> Result<TopicRecord, String> {
        let validated = input.validate()?;
        SqliteEnginePersistence::execute(self.tx.clone(), self.op_timeout, |reply| {
            DbCommand::CreateTopicRecord {
                input: validated,
                reply,
            }
        })
        .await
    }

    /// Idempotent topic update returning `DomainWriteError` to distinguish deterministic failures
    /// (validation, missing id, UNIQUE conflict) from ambiguous worker/channel/timeout failures.
    pub async fn update_topic(
        &self,
        topic_id: i64,
        input: TopicUpsertInput,
    ) -> Result<TopicRecord, DomainWriteError> {
        let validated = input.validate().map_err(DomainWriteError::Deterministic)?;
        SqliteEnginePersistence::execute_classified(self.tx.clone(), self.op_timeout, |reply| {
            DbCommand::UpdateTopicRecord {
                topic_id,
                input: validated,
                reply,
            }
        })
        .await
    }

    pub async fn delete_topic(&self, topic_id: i64) -> Result<(), String> {
        if topic_id == 1 {
            return Err("Default topic (id=1) cannot be deleted".to_string());
        }
        SqliteEnginePersistence::execute(self.tx.clone(), self.op_timeout, |reply| {
            DbCommand::DeleteTopic { topic_id, reply }
        })
        .await
    }

    pub async fn get_preference(&self, key: impl Into<String>) -> Result<Option<String>, String> {
        let key = key.into();
        if key.trim().is_empty() {
            return Err("Preference key cannot be empty".to_string());
        }
        SqliteEnginePersistence::execute(self.tx.clone(), self.op_timeout, |reply| {
            DbCommand::GetPreference { key, reply }
        })
        .await
    }

    pub async fn get_all_preferences(&self) -> Result<BTreeMap<String, String>, String> {
        SqliteEnginePersistence::execute(self.tx.clone(), self.op_timeout, |reply| {
            DbCommand::GetAllPreferences { reply }
        })
        .await
    }

    pub async fn set_preference(
        &self,
        key: impl Into<String>,
        value: impl Into<String>,
    ) -> Result<(), String> {
        let key = key.into();
        if key.trim().is_empty() {
            return Err("Preference key cannot be empty".to_string());
        }
        let value = value.into();
        SqliteEnginePersistence::execute(self.tx.clone(), self.op_timeout, |reply| {
            DbCommand::SetPreference { key, value, reply }
        })
        .await
    }

    pub async fn get_stats_summary(
        &self,
        period: StatsPeriod,
        topic_id: Option<i64>,
    ) -> Result<StatsSummary, String> {
        let today = Local::now().date_naive();
        self.get_stats_summary_at(period, topic_id, today).await
    }

    pub async fn get_stats_summary_at(
        &self,
        period: StatsPeriod,
        topic_id: Option<i64>,
        reference_date: NaiveDate,
    ) -> Result<StatsSummary, String> {
        let (start, end) = resolve_period_bounds(period, reference_date);
        let range = self
            .get_stats_range(
                start.format("%Y-%m-%d").to_string(),
                end.format("%Y-%m-%d").to_string(),
                topic_id,
            )
            .await?;
        Ok(range.summary)
    }

    pub async fn get_stats_range(
        &self,
        start_date: impl Into<String>,
        end_date: impl Into<String>,
        topic_id: Option<i64>,
    ) -> Result<StatsRangeResult, String> {
        let start_str = start_date.into();
        let end_str = end_date.into();
        let start_d = parse_canonical_date(&start_str, "start_date")?;
        let end_d = parse_canonical_date(&end_str, "end_date")?;
        if start_d > end_d {
            return Err(format!(
                "Invalid date range: start_date ({start_str}) > end_date ({end_str})"
            ));
        }

        SqliteEnginePersistence::execute(self.tx.clone(), self.op_timeout, |reply| {
            DbCommand::GetStatsRange {
                start_date: start_str,
                end_date: end_str,
                topic_id,
                reply,
            }
        })
        .await
    }

    pub async fn get_widget_settings(&self) -> Result<WidgetSettingsRecord, String> {
        SqliteEnginePersistence::execute(self.tx.clone(), self.op_timeout, |reply| {
            DbCommand::GetWidgetSettings { reply }
        })
        .await
    }

    pub async fn save_widget_settings(
        &self,
        settings: WidgetSettingsRecord,
    ) -> Result<WidgetSettingsRecord, String> {
        let validated = settings.validate()?;
        SqliteEnginePersistence::execute(self.tx.clone(), self.op_timeout, |reply| {
            DbCommand::SaveWidgetSettings {
                settings: validated,
                reply,
            }
        })
        .await
    }
}
