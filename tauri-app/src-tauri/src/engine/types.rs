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

use chrono::{
    DateTime, Duration as ChronoDuration, FixedOffset, NaiveDate, SecondsFormat, Timelike, Utc,
};
use serde::{Deserialize, Serialize, Serializer};

pub const CLASSIFIER_VERSION: u32 = 1;

fn serialize_u64_as_string<S>(value: &u64, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    serializer.serialize_str(&value.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimerMode {
    Focus,
    ShortBreak,
    LongBreak,
}

impl TimerMode {
    pub fn as_db_str(self) -> &'static str {
        match self {
            TimerMode::Focus => "focus",
            TimerMode::ShortBreak => "short_break",
            TimerMode::LongBreak => "long_break",
        }
    }

    pub fn from_db_str(value: &str) -> Result<Self, String> {
        match value {
            "focus" => Ok(TimerMode::Focus),
            "short_break" => Ok(TimerMode::ShortBreak),
            "long_break" => Ok(TimerMode::LongBreak),
            other => Err(format!("Unknown timer mode in database: {other}")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimerStatus {
    Idle,
    Running,
    Paused,
    AlarmRinging,
}

impl TimerStatus {
    pub fn as_db_str(self) -> &'static str {
        match self {
            TimerStatus::Idle => "idle",
            TimerStatus::Running => "running",
            TimerStatus::Paused => "paused",
            TimerStatus::AlarmRinging => "alarm_ringing",
        }
    }

    pub fn from_db_str(value: &str) -> Result<Self, String> {
        match value {
            "idle" => Ok(TimerStatus::Idle),
            "running" => Ok(TimerStatus::Running),
            "paused" => Ok(TimerStatus::Paused),
            "alarm_ringing" => Ok(TimerStatus::AlarmRinging),
            other => Err(format!("Unknown timer status in database: {other}")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopicTimerConfig {
    pub id: i64,
    pub name: String,
    pub focus_time_ms: u64,
    pub short_break_time_ms: u64,
    pub long_break_time_ms: u64,
    pub session_length: u32,
    pub autostart_next_session: bool,
}

impl Default for TopicTimerConfig {
    fn default() -> Self {
        Self {
            id: 1,
            name: "Default".to_string(),
            focus_time_ms: 25 * 60 * 1000,
            short_break_time_ms: 5 * 60 * 1000,
            long_break_time_ms: 15 * 60 * 1000,
            session_length: 4,
            autostart_next_session: false,
        }
    }
}

impl TopicTimerConfig {
    pub fn duration_for(&self, mode: TimerMode) -> u64 {
        match mode {
            TimerMode::Focus => self.focus_time_ms.max(1000),
            TimerMode::ShortBreak => self.short_break_time_ms.max(1000),
            TimerMode::LongBreak => self.long_break_time_ms.max(1000),
        }
    }

    pub fn safe_session_length(&self) -> u32 {
        self.session_length.max(1)
    }
}

/// Public snapshot emitted over Tauri IPC (`timer:state`) to all windows.
/// `revision` is serialized as a decimal string for safe `BigInt` comparison in JavaScript.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerSnapshot {
    #[serde(serialize_with = "serialize_u64_as_string")]
    pub revision: u64,
    pub mode: TimerMode,
    pub status: TimerStatus,
    pub remaining_ms: u64,
    pub total_ms: u64,
    pub progress: f64,
    pub current_focus_count: u32,
    pub total_focus_count: u32,
    pub topic_id: i64,
    pub topic_name: String,
    pub show_brand_title: bool,
    pub alarm_ringing: bool,
    pub can_undo_reset: bool,
    pub recovery_failed: bool,
    pub last_persistence_error: Option<String>,
}

/// Operational continuity record persisted by `EnginePersistence` (never confused with `stat`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedTimerSnapshot {
    pub topic_id: i64,
    pub mode: TimerMode,
    pub status: TimerStatus,
    pub remaining_ms: u64,
    pub total_ms: u64,
    pub current_focus_count: u32,
    pub total_focus_count: u32,
}

/// Time-of-day stat bucket matching Tomato's `Stat.kt` (Q1..Q4 for Focus, Break for breaks).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatBucket {
    Q1,    // 06:00 - 12:00
    Q2,    // 12:00 - 18:00
    Q3,    // 18:00 - 00:00
    Q4,    // 00:00 - 06:00
    Break, // Break time
}

impl StatBucket {
    pub fn as_canonical_str(self) -> &'static str {
        match self {
            StatBucket::Q1 => "q1",
            StatBucket::Q2 => "q2",
            StatBucket::Q3 => "q3",
            StatBucket::Q4 => "q4",
            StatBucket::Break => "break",
        }
    }

    fn from_hour(hour: u32, mode: TimerMode) -> Self {
        if mode != TimerMode::Focus {
            return StatBucket::Break;
        }
        match hour {
            6..=11 => StatBucket::Q1,
            12..=17 => StatBucket::Q2,
            18..=23 => StatBucket::Q3,
            _ => StatBucket::Q4,
        }
    }
}

/// Pre-calculated immutable time slice for a single `(date, bucket)` pair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatSlice {
    pub date: String, // YYYY-MM-DD
    pub bucket: StatBucket,
    pub elapsed_ms: u64,
}

/// Truncates a UTC timestamp to exact millisecond precision so the persisted `ended_at_utc`
/// and the millisecond-granularity slice classifier operate on the exact same instant (B4).
pub fn normalize_utc_to_millis(dt: DateTime<Utc>) -> DateTime<Utc> {
    DateTime::from_timestamp_millis(dt.timestamp_millis())
        .expect("normalized millisecond timestamp is always in range")
}

/// Splits `[ended_at_fixed - elapsed_ms, ended_at_fixed)` across exact 00:00, 06:00, 12:00, 18:00
/// boundaries using pure integer millisecond arithmetic with checked conversions (B2/B4).
/// Guarantee: `slices.iter().map(|s| s.elapsed_ms).sum::<u64>() == elapsed_ms`.
pub fn split_elapsed_by_day_and_quarter(
    ended_at_utc: DateTime<Utc>,
    utc_offset_seconds: i32,
    elapsed_ms: u64,
    mode: TimerMode,
) -> Result<Vec<StatSlice>, String> {
    if elapsed_ms == 0 {
        return Ok(Vec::new());
    }

    let elapsed_i64 = i64::try_from(elapsed_ms)
        .map_err(|_| format!("elapsed_ms ({elapsed_ms}) exceeds i64::MAX"))?;
    let total_delta = ChronoDuration::try_milliseconds(elapsed_i64)
        .ok_or_else(|| format!("elapsed_ms ({elapsed_ms}) out of chrono::Duration range"))?;
    let offset = FixedOffset::east_opt(utc_offset_seconds)
        .ok_or_else(|| format!("Invalid utc_offset_seconds: {utc_offset_seconds}"))?;

    let normalized_end = normalize_utc_to_millis(ended_at_utc);
    let end_fixed = normalized_end.with_timezone(&offset);
    let mut cursor = end_fixed
        .checked_sub_signed(total_delta)
        .ok_or_else(|| "Timestamp underflow computing flush start".to_string())?;
    let mut remaining = elapsed_ms;
    let mut slices: Vec<StatSlice> = Vec::new();

    while remaining > 0 {
        let hour = cursor.hour();
        let ms_into_day: u64 = u64::from(hour) * 3_600_000
            + u64::from(cursor.minute()) * 60_000
            + u64::from(cursor.second()) * 1_000
            + u64::from(cursor.timestamp_subsec_millis());

        let next_boundary_ms: u64 = if mode != TimerMode::Focus {
            24 * 3_600_000
        } else {
            match hour {
                0..=5 => 6 * 3_600_000,
                6..=11 => 12 * 3_600_000,
                12..=17 => 18 * 3_600_000,
                _ => 24 * 3_600_000,
            }
        };

        let ms_to_boundary = next_boundary_ms.saturating_sub(ms_into_day).max(1);
        let chunk = remaining.min(ms_to_boundary);
        let chunk_i64 =
            i64::try_from(chunk).map_err(|_| format!("slice chunk ({chunk}) exceeds i64::MAX"))?;
        let chunk_delta = ChronoDuration::try_milliseconds(chunk_i64)
            .ok_or_else(|| format!("slice chunk ({chunk}) out of chrono::Duration range"))?;

        let date = cursor.format("%Y-%m-%d").to_string();
        let bucket = StatBucket::from_hour(hour, mode);

        if let Some(last) = slices.last_mut() {
            if last.date == date && last.bucket == bucket {
                last.elapsed_ms = last
                    .elapsed_ms
                    .checked_add(chunk)
                    .ok_or_else(|| "StatSlice elapsed_ms overflow".to_string())?;
            } else {
                slices.push(StatSlice {
                    date,
                    bucket,
                    elapsed_ms: chunk,
                });
            }
        } else {
            slices.push(StatSlice {
                date,
                bucket,
                elapsed_ms: chunk,
            });
        }

        cursor = cursor
            .checked_add_signed(chunk_delta)
            .ok_or_else(|| "Timestamp overflow advancing flush cursor".to_string())?;
        remaining -= chunk;
    }

    Ok(slices)
}

/// Produces the deterministic canonical string for `slices_canonical`:
/// stably sorted by `(date ASC, bucket ASC)` where `q1 < q2 < q3 < q4 < break`,
/// formatted as `YYYY-MM-DD:<bucket>:<integer_ms>` joined by `;`.
pub fn canonicalize_slices(slices: &[StatSlice]) -> String {
    let mut sorted = slices.to_vec();
    sorted.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.bucket.cmp(&b.bucket)));
    sorted
        .into_iter()
        .map(|s| {
            format!(
                "{}:{}:{}",
                s.date,
                s.bucket.as_canonical_str(),
                s.elapsed_ms
            )
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// Atomic, immutable delta of elapsed activity carrying stable identity and pre-calculated slices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElapsedFlush {
    pub flush_id: String,
    pub boot_id: String,
    pub topic_id: i64,
    pub mode: TimerMode,
    pub elapsed_ms: u64,
    pub ended_at_utc: String,
    pub utc_offset_seconds: i32,
    pub classifier_version: u32,
    pub slices: Vec<StatSlice>,
    pub slices_canonical: String,
}

impl ElapsedFlush {
    pub fn try_new(
        flush_id: String,
        boot_id: String,
        topic_id: i64,
        mode: TimerMode,
        elapsed_ms: u64,
        ended_at_utc: DateTime<Utc>,
        utc_offset_seconds: i32,
    ) -> Result<Self, String> {
        let normalized_end = normalize_utc_to_millis(ended_at_utc);
        let slices =
            split_elapsed_by_day_and_quarter(normalized_end, utc_offset_seconds, elapsed_ms, mode)?;
        let slices_canonical = canonicalize_slices(&slices);
        let flush = Self {
            flush_id,
            boot_id,
            topic_id,
            mode,
            elapsed_ms,
            ended_at_utc: normalized_end.to_rfc3339_opts(SecondsFormat::Millis, true),
            utc_offset_seconds,
            classifier_version: CLASSIFIER_VERSION,
            slices,
            slices_canonical,
        };
        flush.validate()?;
        Ok(flush)
    }

    pub fn new(
        flush_id: String,
        boot_id: String,
        topic_id: i64,
        mode: TimerMode,
        elapsed_ms: u64,
        ended_at_utc: DateTime<Utc>,
        utc_offset_seconds: i32,
    ) -> Self {
        Self::try_new(
            flush_id,
            boot_id,
            topic_id,
            mode,
            elapsed_ms,
            ended_at_utc,
            utc_offset_seconds,
        )
        .expect("ElapsedFlush::new called with invalid parameters")
    }

    /// Validates full internal consistency between `elapsed_ms`, `mode`, `slices`,
    /// `slices_canonical`, date format, and SQLite integer bounds (B1/B2).
    pub fn validate(&self) -> Result<(), String> {
        if self.flush_id.trim().is_empty() {
            return Err("Integrity error: flush_id cannot be empty".to_string());
        }
        if self.boot_id.trim().is_empty() {
            return Err("Integrity error: boot_id cannot be empty".to_string());
        }
        i64::try_from(self.elapsed_ms).map_err(|_| {
            format!(
                "Integrity error: elapsed_ms ({}) exceeds i64::MAX",
                self.elapsed_ms
            )
        })?;
        FixedOffset::east_opt(self.utc_offset_seconds).ok_or_else(|| {
            format!(
                "Integrity error: invalid utc_offset_seconds ({})",
                self.utc_offset_seconds
            )
        })?;

        if self.elapsed_ms == 0 {
            if !self.slices.is_empty() || !self.slices_canonical.is_empty() {
                return Err(
                    "Integrity error: zero-duration flush must not carry slices or slices_canonical"
                        .to_string(),
                );
            }
            return Ok(());
        }

        if self.slices.is_empty() {
            return Err(format!(
                "Integrity error: flush '{}' has elapsed_ms={} but empty slices",
                self.flush_id, self.elapsed_ms
            ));
        }

        let mut total_slice_ms: u64 = 0;
        for slice in &self.slices {
            if slice.elapsed_ms == 0 {
                return Err(format!(
                    "Integrity error: flush '{}' contains a zero-duration slice",
                    self.flush_id
                ));
            }
            i64::try_from(slice.elapsed_ms).map_err(|_| {
                format!(
                    "Integrity error: slice elapsed_ms ({}) exceeds i64::MAX",
                    slice.elapsed_ms
                )
            })?;

            if slice.date.len() != 10 || NaiveDate::parse_from_str(&slice.date, "%Y-%m-%d").is_err()
            {
                return Err(format!(
                    "Integrity error: slice date '{}' is not canonical YYYY-MM-DD",
                    slice.date
                ));
            }

            let bucket_valid = match self.mode {
                TimerMode::Focus => !matches!(slice.bucket, StatBucket::Break),
                TimerMode::ShortBreak | TimerMode::LongBreak => {
                    matches!(slice.bucket, StatBucket::Break)
                }
            };
            if !bucket_valid {
                return Err(format!(
                    "Integrity error: slice bucket '{:?}' is incompatible with mode '{:?}'",
                    slice.bucket, self.mode
                ));
            }

            total_slice_ms = total_slice_ms
                .checked_add(slice.elapsed_ms)
                .ok_or_else(|| {
                    format!(
                        "Integrity error: slice sum overflow in flush '{}'",
                        self.flush_id
                    )
                })?;
        }

        if total_slice_ms != self.elapsed_ms {
            return Err(format!(
                "Integrity error: flush '{}' slice sum ({total_slice_ms}) != elapsed_ms ({})",
                self.flush_id, self.elapsed_ms
            ));
        }

        let expected_canonical = canonicalize_slices(&self.slices);
        if expected_canonical != self.slices_canonical {
            return Err(format!(
                "Integrity error: flush '{}' slices_canonical ('{}') does not match canonicalized slices ('{}')",
                self.flush_id, self.slices_canonical, expected_canonical
            ));
        }

        Ok(())
    }
}

/// Observable startup recovery result distinguishing clean start, recovery, and load error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryOutcome {
    CleanStart,
    Recovered(PersistedTimerSnapshot),
    Failed(String),
}
