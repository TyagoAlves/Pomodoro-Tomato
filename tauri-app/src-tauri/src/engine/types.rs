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

use serde::{Deserialize, Serialize, Serializer};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimerStatus {
    Idle,
    Running,
    Paused,
    AlarmRinging,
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

/// Atomic delta of elapsed activity to flush into `stat` alongside a snapshot update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElapsedFlush {
    pub topic_id: i64,
    pub mode: TimerMode,
    pub elapsed_ms: u64,
}

/// Observable startup recovery result distinguishing clean start, recovery, and load error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryOutcome {
    CleanStart,
    Recovered(PersistedTimerSnapshot),
    Failed(String),
}
