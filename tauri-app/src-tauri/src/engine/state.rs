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

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chrono::{Local, Utc};

use super::types::{
    ElapsedFlush, PersistedTimerSnapshot, RecoveryOutcome, TimerMode, TimerSnapshot, TimerStatus,
    TopicTimerConfig,
};

static BOOT_COUNTER: AtomicU64 = AtomicU64::new(1);

fn generate_boot_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = BOOT_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("b{nanos:x}-{seq}")
}

pub const CHECKPOINT_INTERVAL_MS: u64 = 60_000;
pub const DEFAULT_RETRY_BASE_BACKOFF: Duration = Duration::from_secs(1);
pub const MAX_RETRY_BACKOFF: Duration = Duration::from_secs(30);

/// Persistence payload produced by a state transition or retry for the async actor to commit.
/// Pending flushes and dirty snapshot state remain marked until `confirm_persistence_ok`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistenceIntent {
    pub flushes: Vec<ElapsedFlush>,
    pub committed_flush_count: usize,
    pub snapshot: Option<PersistedTimerSnapshot>,
}

/// Result of a state machine command or tick.
#[derive(Debug, Clone, PartialEq)]
pub struct TransitionOutput {
    pub snapshot: TimerSnapshot,
    pub persistence: Option<PersistenceIntent>,
}

#[derive(Debug, Clone)]
struct UndoSnapshot {
    mode: TimerMode,
    status: TimerStatus,
    remaining_ms: u64,
    total_ms: u64,
    current_focus_count: u32,
    total_focus_count: u32,
    show_brand_title: bool,
}

/// Pure, synchronous, Tauri-independent Pomodoro state machine driven by monotonic `Instant`.
/// All I/O is returned as explicit `PersistenceIntent` values so the Tokio actor can await
/// async persistence without blocking executor threads, retry with exponential backoff,
/// and block mutations fail-closed when startup recovery fails.
pub struct PomodoroStateMachine {
    boot_id: String,
    flush_seq: u64,
    topic: TopicTimerConfig,
    pending_topic_config: Option<TopicTimerConfig>,
    mode: TimerMode,
    status: TimerStatus,
    base_remaining_ms: u64,
    total_ms: u64,
    last_captured_remaining_ms: u64,
    pending_flushes: Vec<ElapsedFlush>,
    snapshot_dirty: bool,
    consecutive_persistence_failures: u32,
    retry_base_backoff: Duration,
    next_retry_at: Option<Instant>,
    recovery_failed: Option<String>,
    last_persistence_error: Option<String>,
    started_at: Option<Instant>,
    current_focus_count: u32,
    total_focus_count: u32,
    show_brand_title: bool,
    undo_snapshot: Option<UndoSnapshot>,
    revision: u64,
    last_emitted_second: Option<u64>,
}

impl PomodoroStateMachine {
    pub fn new(topic: TopicTimerConfig) -> Self {
        Self::with_retry_backoff(topic, DEFAULT_RETRY_BASE_BACKOFF)
    }

    pub fn with_retry_backoff(topic: TopicTimerConfig, retry_base_backoff: Duration) -> Self {
        let total_ms = topic.duration_for(TimerMode::Focus);
        let total_focus_count = topic.safe_session_length();
        Self {
            boot_id: generate_boot_id(),
            flush_seq: 0,
            topic,
            pending_topic_config: None,
            mode: TimerMode::Focus,
            status: TimerStatus::Idle,
            base_remaining_ms: total_ms,
            total_ms,
            last_captured_remaining_ms: total_ms,
            pending_flushes: Vec::new(),
            snapshot_dirty: false,
            consecutive_persistence_failures: 0,
            retry_base_backoff: retry_base_backoff.max(Duration::from_millis(1)),
            next_retry_at: None,
            recovery_failed: None,
            last_persistence_error: None,
            started_at: None,
            current_focus_count: 1,
            total_focus_count,
            show_brand_title: true,
            undo_snapshot: None,
            revision: 1,
            last_emitted_second: None,
        }
    }

    /// Fail-closed guard (A2): blocks any mutating command when startup recovery failed,
    /// preventing accidental overwrite of persisted data.
    fn ensure_operational(&self) -> Result<(), String> {
        if let Some(ref reason) = self.recovery_failed {
            return Err(format!(
                "Pomodoro engine is locked after startup recovery failure: {reason}"
            ));
        }
        Ok(())
    }

    /// Applies startup recovery from an explicit load result, distinguishing clean start,
    /// successful recovery, and fail-closed load error (A2).
    pub fn apply_recovery(
        &mut self,
        load_result: Result<Option<PersistedTimerSnapshot>, String>,
    ) -> (RecoveryOutcome, Option<PersistenceIntent>) {
        self.apply_recovery_with_topic(load_result, None)
    }

    /// Applies startup recovery together with the resolved `TopicTimerConfig` for custom topics (B3).
    /// If the snapshot references a `topic_id` that does not match `self.topic.id` and no matching
    /// `recovered_topic` was provided, fails closed instead of silently discarding the snapshot.
    pub fn apply_recovery_with_topic(
        &mut self,
        load_result: Result<Option<PersistedTimerSnapshot>, String>,
        recovered_topic: Option<TopicTimerConfig>,
    ) -> (RecoveryOutcome, Option<PersistenceIntent>) {
        match load_result {
            Err(err) => {
                self.recovery_failed = Some(err.clone());
                self.last_persistence_error = Some(err.clone());
                (RecoveryOutcome::Failed(err), None)
            }
            Ok(None) => (RecoveryOutcome::CleanStart, None),
            Ok(Some(saved)) => {
                if saved.topic_id != self.topic.id {
                    match recovered_topic {
                        Some(topic_cfg) if topic_cfg.id == saved.topic_id => {
                            self.topic = topic_cfg;
                        }
                        _ => {
                            let err = format!(
                                "Integrity error: recovered snapshot references topic_id {} which does not match loaded topic {}",
                                saved.topic_id, self.topic.id
                            );
                            self.recovery_failed = Some(err.clone());
                            self.last_persistence_error = Some(err.clone());
                            return (RecoveryOutcome::Failed(err), None);
                        }
                    }
                }

                self.mode = saved.mode;
                self.total_ms = saved.total_ms.max(1000);
                self.current_focus_count = saved.current_focus_count.max(1);
                self.total_focus_count = saved.total_focus_count.max(1);
                self.started_at = None;
                self.undo_snapshot = None;

                let intent = match saved.status {
                    TimerStatus::Idle => {
                        self.status = TimerStatus::Idle;
                        self.base_remaining_ms = self.total_ms;
                        self.last_captured_remaining_ms = self.total_ms;
                        self.show_brand_title = true;
                        None
                    }
                    TimerStatus::Running | TimerStatus::Paused => {
                        // Restore as Paused with last checkpoint remaining_ms (never subtract offline time).
                        let clamped = saved.remaining_ms.clamp(1, self.total_ms);
                        self.status = TimerStatus::Paused;
                        self.base_remaining_ms = clamped;
                        self.last_captured_remaining_ms = clamped;
                        self.show_brand_title = false;
                        None
                    }
                    TimerStatus::AlarmRinging => {
                        // Expiration already advanced the cycle once when AlarmRinging was saved.
                        // Restore cleanly to Idle on that interval without double-advancing.
                        self.status = TimerStatus::Idle;
                        self.base_remaining_ms = self.total_ms;
                        self.last_captured_remaining_ms = self.total_ms;
                        self.show_brand_title = false;
                        self.snapshot_dirty = true;
                        Some(self.build_persistence_intent(None))
                    }
                };

                (RecoveryOutcome::Recovered(saved), intent)
            }
        }
    }

    /// Confirms that the persistence intent succeeded atomically: drains committed flushes,
    /// clears dirty snapshot flag, resets backoff, and clears error state (C1).
    pub fn confirm_persistence_ok(&mut self, committed_flush_count: usize) {
        let drain_count = committed_flush_count.min(self.pending_flushes.len());
        self.pending_flushes.drain(0..drain_count);
        self.snapshot_dirty = false;
        self.consecutive_persistence_failures = 0;
        self.next_retry_at = None;
        self.last_persistence_error = None;
    }

    /// Records a persistence failure while keeping both `snapshot_dirty` and `pending_flushes`
    /// intact and scheduling an exponential retry backoff (C1).
    pub fn record_persistence_error(&mut self, error: String, now: Instant) {
        self.snapshot_dirty = true;
        self.last_persistence_error = Some(error);
        self.consecutive_persistence_failures =
            self.consecutive_persistence_failures.saturating_add(1);
        let shift = self
            .consecutive_persistence_failures
            .saturating_sub(1)
            .min(5);
        let multiplier = 1u32 << shift;
        let delay = self
            .retry_base_backoff
            .saturating_mul(multiplier)
            .min(MAX_RETRY_BACKOFF);
        self.next_retry_at = Some(now + delay);
    }

    pub fn has_pending_persistence(&self) -> bool {
        self.recovery_failed.is_none() && (self.snapshot_dirty || !self.pending_flushes.is_empty())
    }

    pub fn next_retry_at(&self) -> Option<Instant> {
        if self.has_pending_persistence() {
            self.next_retry_at
        } else {
            None
        }
    }

    /// Builds a fresh retry intent containing all queued deltas and the latest desired snapshot.
    pub fn build_retry_intent(&mut self, now: Instant) -> Option<PersistenceIntent> {
        if !self.has_pending_persistence() {
            return None;
        }
        let _ = self.normalize_expiration(now);
        let remaining = self.current_remaining_ms(now);
        let desired_snapshot = self.desired_persisted_snapshot(remaining);
        Some(self.build_persistence_intent(desired_snapshot))
    }

    pub fn pending_flush_ms(&self) -> u64 {
        self.pending_flushes.iter().map(|f| f.elapsed_ms).sum()
    }

    pub fn is_running(&self) -> bool {
        self.recovery_failed.is_none() && self.status == TimerStatus::Running
    }

    pub fn topic_id(&self) -> i64 {
        self.topic.id
    }

    /// Applies an updated topic configuration after SQLite commit confirmation (S3.3 4.1):
    /// - Inactive topic: no-op, returns `None`.
    /// - Active topic in `Idle`: applies immediately without restarting the actor and returns `Some(snapshot)`.
    /// - Active topic in `Running`/`Paused`/`AlarmRinging`: stores `pending_topic_config` without
    ///   mutating the active session; takes effect on the next explicit cycle reset/start.
    pub fn apply_updated_topic_config(
        &mut self,
        updated: TopicTimerConfig,
        now: Instant,
    ) -> Option<TimerSnapshot> {
        if updated.id != self.topic.id {
            return None;
        }
        if self.status == TimerStatus::Idle {
            self.topic = updated;
            self.pending_topic_config = None;
            let duration = self.topic.duration_for(self.mode);
            self.total_ms = duration;
            self.base_remaining_ms = duration;
            self.last_captured_remaining_ms = duration;
            self.total_focus_count = self.topic.safe_session_length();
            self.bump_revision(now);
            Some(self.snapshot(now))
        } else {
            self.pending_topic_config = Some(updated);
            None
        }
    }

    pub fn current_remaining_ms(&self, now: Instant) -> u64 {
        match (self.status, self.started_at) {
            (TimerStatus::Running, Some(started)) => {
                let elapsed = now.saturating_duration_since(started).as_millis() as u64;
                self.base_remaining_ms.saturating_sub(elapsed)
            }
            _ => self.base_remaining_ms,
        }
    }

    pub fn snapshot(&self, now: Instant) -> TimerSnapshot {
        let remaining_ms = self.current_remaining_ms(now);
        let progress = if self.total_ms == 0 {
            0.0
        } else {
            ((self.total_ms.saturating_sub(remaining_ms)) as f64 / self.total_ms as f64)
                .clamp(0.0, 1.0)
        };

        TimerSnapshot {
            revision: self.revision,
            mode: self.mode,
            status: self.status,
            remaining_ms,
            total_ms: self.total_ms,
            progress,
            current_focus_count: self.current_focus_count,
            total_focus_count: self.total_focus_count,
            topic_id: self.topic.id,
            topic_name: self.topic.name.clone(),
            show_brand_title: self.show_brand_title,
            alarm_ringing: self.status == TimerStatus::AlarmRinging,
            can_undo_reset: self.undo_snapshot.is_some(),
            recovery_failed: self.recovery_failed.is_some(),
            last_persistence_error: self.last_persistence_error.clone(),
        }
    }

    /// Explicit overflow policy (A3): strictly monotonic u64; panics explicitly on overflow
    /// instead of silently saturating and violating ordering guarantees.
    fn bump_revision(&mut self, now: Instant) {
        self.revision = self
            .revision
            .checked_add(1)
            .expect("Pomodoro timer revision overflowed u64::MAX");
        self.last_emitted_second = Some(self.current_remaining_ms(now).div_ceil(1000));
    }

    fn desired_persisted_snapshot(&self, remaining_ms: u64) -> Option<PersistedTimerSnapshot> {
        if self.status == TimerStatus::Idle {
            None
        } else {
            Some(PersistedTimerSnapshot {
                topic_id: self.topic.id,
                mode: self.mode,
                status: self.status,
                remaining_ms,
                total_ms: self.total_ms,
                current_focus_count: self.current_focus_count,
                total_focus_count: self.total_focus_count,
            })
        }
    }

    fn build_persistence_intent(
        &self,
        snapshot: Option<PersistedTimerSnapshot>,
    ) -> PersistenceIntent {
        PersistenceIntent {
            flushes: self.pending_flushes.clone(),
            committed_flush_count: self.pending_flushes.len(),
            snapshot,
        }
    }

    /// Captures elapsed activity since the last capture into `pending_flushes` with a stable
    /// `flush_id`, frozen `ended_at_utc` + `utc_offset_seconds`, and pre-calculated `slices`.
    /// Deltas remain in `pending_flushes` until `confirm_persistence_ok` confirms durable write.
    fn queue_elapsed_delta(&mut self, current_remaining_ms: u64) {
        let delta = self
            .last_captured_remaining_ms
            .saturating_sub(current_remaining_ms);
        self.last_captured_remaining_ms = current_remaining_ms;
        if delta > 0 {
            self.flush_seq = self
                .flush_seq
                .checked_add(1)
                .expect("Pomodoro flush sequence overflowed u64::MAX");
            let flush_id = format!("{}-{}", self.boot_id, self.flush_seq);
            // B4: Capture UTC timestamp and local offset from a single Local::now() instant.
            let now_local = Local::now();
            let utc_offset_seconds = now_local.offset().local_minus_utc();
            let ended_at_utc = now_local.with_timezone(&Utc);
            self.pending_flushes.push(ElapsedFlush::new(
                flush_id,
                self.boot_id.clone(),
                self.topic.id,
                self.mode,
                delta,
                ended_at_utc,
                utc_offset_seconds,
            ));
        }
    }

    fn compute_next_cycle(&self) -> (TimerMode, u32) {
        match self.mode {
            TimerMode::Focus => {
                if self.current_focus_count >= self.total_focus_count {
                    (TimerMode::LongBreak, self.current_focus_count)
                } else {
                    (TimerMode::ShortBreak, self.current_focus_count)
                }
            }
            TimerMode::ShortBreak => (TimerMode::Focus, self.current_focus_count + 1),
            TimerMode::LongBreak => (TimerMode::Focus, 1),
        }
    }

    /// Normalizes expiration before processing any temporal command (C2).
    fn normalize_expiration(&mut self, now: Instant) -> Option<PersistenceIntent> {
        if self.recovery_failed.is_some()
            || self.status != TimerStatus::Running
            || self.current_remaining_ms(now) > 0
        {
            return None;
        }

        self.queue_elapsed_delta(0);
        let (next_mode, next_focus_count) = self.compute_next_cycle();
        let next_total_ms = self.topic.duration_for(next_mode);

        self.mode = next_mode;
        self.current_focus_count = next_focus_count;
        self.total_ms = next_total_ms;
        self.base_remaining_ms = next_total_ms;
        self.last_captured_remaining_ms = next_total_ms;
        self.started_at = None;
        self.status = TimerStatus::AlarmRinging;
        self.show_brand_title = false;
        self.undo_snapshot = None;
        self.snapshot_dirty = true;

        let persisted = self.desired_persisted_snapshot(next_total_ms);
        self.bump_revision(now);
        Some(self.build_persistence_intent(persisted))
    }

    /// Reads current state (always allowed even in fail-closed mode so errors remain observable).
    pub fn get_state(&mut self, now: Instant) -> (TimerSnapshot, Option<PersistenceIntent>) {
        let intent = self.normalize_expiration(now);
        (self.snapshot(now), intent)
    }

    /// Starts or pauses the timer. Blocked fail-closed if startup recovery failed (A2).
    pub fn toggle(&mut self, now: Instant) -> Result<TransitionOutput, String> {
        self.ensure_operational()?;

        if let Some(intent) = self.normalize_expiration(now) {
            return Ok(TransitionOutput {
                snapshot: self.snapshot(now),
                persistence: Some(intent),
            });
        }

        self.undo_snapshot = None;

        let persistence = match self.status {
            TimerStatus::Idle | TimerStatus::Paused => {
                self.status = TimerStatus::Running;
                self.show_brand_title = false;
                self.started_at = Some(now);
                self.snapshot_dirty = true;
                let persisted = self.desired_persisted_snapshot(self.base_remaining_ms);
                self.bump_revision(now);
                Some(self.build_persistence_intent(persisted))
            }
            TimerStatus::Running => {
                let remaining = self.current_remaining_ms(now);
                self.base_remaining_ms = remaining;
                self.started_at = None;
                self.status = TimerStatus::Paused;
                self.queue_elapsed_delta(remaining);
                self.snapshot_dirty = true;
                let persisted = self.desired_persisted_snapshot(remaining);
                self.bump_revision(now);
                Some(self.build_persistence_intent(persisted))
            }
            TimerStatus::AlarmRinging => {
                return self.stop_alarm(now);
            }
        };

        Ok(TransitionOutput {
            snapshot: self.snapshot(now),
            persistence,
        })
    }

    /// Periodic tick driven by the single Tokio actor.
    /// Retries of failed persistence are scheduled separately via `next_retry_at` backoff,
    /// avoiding 250ms retry hammering.
    pub fn tick(&mut self, now: Instant) -> Option<TransitionOutput> {
        if self.recovery_failed.is_some() || self.status != TimerStatus::Running {
            return None;
        }

        if let Some(intent) = self.normalize_expiration(now) {
            return Some(TransitionOutput {
                snapshot: self.snapshot(now),
                persistence: Some(intent),
            });
        }

        let remaining = self.current_remaining_ms(now);
        let unflushed = self.last_captured_remaining_ms.saturating_sub(remaining);
        let mut persistence = None;

        // Periodic 60s checkpoint flush (does NOT hammer every 250ms on failure).
        if unflushed >= CHECKPOINT_INTERVAL_MS {
            self.queue_elapsed_delta(remaining);
            self.snapshot_dirty = true;
            let persisted = self.desired_persisted_snapshot(remaining);
            persistence = Some(self.build_persistence_intent(persisted));
        }

        let current_second = remaining.div_ceil(1000);
        if self.last_emitted_second != Some(current_second) || persistence.is_some() {
            self.bump_revision(now);
            return Some(TransitionOutput {
                snapshot: self.snapshot(now),
                persistence,
            });
        }

        None
    }

    /// Stops an active alarm without advancing the cycle a second time.
    pub fn stop_alarm(&mut self, now: Instant) -> Result<TransitionOutput, String> {
        self.ensure_operational()?;

        if self.status != TimerStatus::AlarmRinging {
            return Ok(TransitionOutput {
                snapshot: self.snapshot(now),
                persistence: None,
            });
        }

        let persistence = if self.topic.autostart_next_session {
            self.status = TimerStatus::Running;
            self.started_at = Some(now);
            self.snapshot_dirty = true;
            let persisted = self.desired_persisted_snapshot(self.base_remaining_ms);
            Some(self.build_persistence_intent(persisted))
        } else {
            self.status = TimerStatus::Idle;
            self.started_at = None;
            if self.mode == TimerMode::Focus && self.current_focus_count == 1 {
                if let Some(pending) = self.pending_topic_config.take() {
                    if pending.id == self.topic.id {
                        self.topic = pending;
                        let focus_ms = self.topic.duration_for(TimerMode::Focus);
                        self.total_ms = focus_ms;
                        self.base_remaining_ms = focus_ms;
                        self.last_captured_remaining_ms = focus_ms;
                        self.total_focus_count = self.topic.safe_session_length();
                    }
                }
            }
            self.snapshot_dirty = true;
            Some(self.build_persistence_intent(None))
        };

        self.bump_revision(now);
        Ok(TransitionOutput {
            snapshot: self.snapshot(now),
            persistence,
        })
    }

    /// Resets the cycle to Idle Focus 1 of N, normalizing expiration first (C2).
    pub fn reset(&mut self, now: Instant) -> Result<TransitionOutput, String> {
        self.ensure_operational()?;

        let _ = self.normalize_expiration(now);

        let current_remaining = self.current_remaining_ms(now);
        self.queue_elapsed_delta(current_remaining);

        self.undo_snapshot = Some(UndoSnapshot {
            mode: self.mode,
            status: match self.status {
                TimerStatus::Running | TimerStatus::Paused => TimerStatus::Paused,
                other => other,
            },
            remaining_ms: current_remaining,
            total_ms: self.total_ms,
            current_focus_count: self.current_focus_count,
            total_focus_count: self.total_focus_count,
            show_brand_title: self.show_brand_title,
        });

        if let Some(pending) = self.pending_topic_config.take() {
            if pending.id == self.topic.id {
                self.topic = pending;
            }
        }

        let focus_ms = self.topic.duration_for(TimerMode::Focus);
        self.mode = TimerMode::Focus;
        self.status = TimerStatus::Idle;
        self.total_ms = focus_ms;
        self.base_remaining_ms = focus_ms;
        self.last_captured_remaining_ms = focus_ms;
        self.started_at = None;
        self.current_focus_count = 1;
        self.total_focus_count = self.topic.safe_session_length();
        self.show_brand_title = true;
        self.snapshot_dirty = true;

        self.bump_revision(now);
        Ok(TransitionOutput {
            snapshot: self.snapshot(now),
            persistence: Some(self.build_persistence_intent(None)),
        })
    }

    /// Restores the state saved immediately prior to the last `reset`.
    pub fn undo_reset(&mut self, now: Instant) -> Result<TransitionOutput, String> {
        self.ensure_operational()?;

        let persistence = if let Some(undo) = self.undo_snapshot.take() {
            self.mode = undo.mode;
            self.status = undo.status;
            self.total_ms = undo.total_ms;
            self.base_remaining_ms = undo.remaining_ms;
            self.last_captured_remaining_ms = undo.remaining_ms;
            self.started_at = None;
            self.current_focus_count = undo.current_focus_count;
            self.total_focus_count = undo.total_focus_count;
            self.show_brand_title = undo.show_brand_title;
            self.snapshot_dirty = true;

            let persisted = self.desired_persisted_snapshot(self.base_remaining_ms);
            self.bump_revision(now);
            Some(self.build_persistence_intent(persisted))
        } else {
            None
        };

        Ok(TransitionOutput {
            snapshot: self.snapshot(now),
            persistence,
        })
    }

    /// Skips the current interval.
    /// - Blocked fail-closed on recovery failure (A2).
    /// - Normalizes expiration first (C2).
    /// - During `AlarmRinging`, stops the alarm WITHOUT advancing the cycle a second time (C3).
    pub fn skip(&mut self, now: Instant) -> Result<TransitionOutput, String> {
        self.ensure_operational()?;

        if let Some(intent) = self.normalize_expiration(now) {
            return Ok(TransitionOutput {
                snapshot: self.snapshot(now),
                persistence: Some(intent),
            });
        }

        if self.status == TimerStatus::AlarmRinging {
            return self.stop_alarm(now);
        }

        self.undo_snapshot = None;
        let current_remaining = self.current_remaining_ms(now);
        self.queue_elapsed_delta(current_remaining);

        let was_running = self.status == TimerStatus::Running;
        let (next_mode, next_focus_count) = self.compute_next_cycle();
        let next_total_ms = self.topic.duration_for(next_mode);

        self.mode = next_mode;
        self.current_focus_count = next_focus_count;
        self.total_ms = next_total_ms;
        self.base_remaining_ms = next_total_ms;
        self.last_captured_remaining_ms = next_total_ms;
        self.show_brand_title = false;
        self.snapshot_dirty = true;

        if was_running {
            self.status = TimerStatus::Running;
            self.started_at = Some(now);
        } else {
            self.status = TimerStatus::Paused;
            self.started_at = None;
        }

        let persisted = self.desired_persisted_snapshot(next_total_ms);
        self.bump_revision(now);
        Ok(TransitionOutput {
            snapshot: self.snapshot(now),
            persistence: Some(self.build_persistence_intent(persisted)),
        })
    }

    /// Switches the active topic when not running. Blocked fail-closed on recovery failure (A2).
    pub fn set_topic(
        &mut self,
        topic: TopicTimerConfig,
        now: Instant,
    ) -> Result<TransitionOutput, String> {
        self.ensure_operational()?;

        if let Some(intent) = self.normalize_expiration(now) {
            return Ok(TransitionOutput {
                snapshot: self.snapshot(now),
                persistence: Some(intent),
            });
        }

        if self.status == TimerStatus::Running {
            return Err("Cannot switch topic while timer is running".to_string());
        }

        self.topic = topic;
        self.pending_topic_config = None;
        self.undo_snapshot = None;
        let focus_ms = self.topic.duration_for(TimerMode::Focus);
        self.mode = TimerMode::Focus;
        self.status = TimerStatus::Idle;
        self.total_ms = focus_ms;
        self.base_remaining_ms = focus_ms;
        self.last_captured_remaining_ms = focus_ms;
        self.started_at = None;
        self.current_focus_count = 1;
        self.total_focus_count = self.topic.safe_session_length();
        self.show_brand_title = true;
        self.snapshot_dirty = true;

        self.bump_revision(now);
        Ok(TransitionOutput {
            snapshot: self.snapshot(now),
            persistence: Some(self.build_persistence_intent(None)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn short_topic(autostart: bool) -> TopicTimerConfig {
        TopicTimerConfig {
            id: 1,
            name: "Test".to_string(),
            focus_time_ms: 10_000,
            short_break_time_ms: 5_000,
            long_break_time_ms: 15_000,
            session_length: 2,
            autostart_next_session: autostart,
        }
    }

    #[test]
    fn monotonic_pause_and_resume_never_subtracts_paused_time() {
        let mut sm = PomodoroStateMachine::new(short_topic(false));
        let t0 = Instant::now();

        let o1 = sm.toggle(t0).unwrap();
        assert_eq!(o1.snapshot.status, TimerStatus::Running);
        assert_eq!(o1.snapshot.remaining_ms, 10_000);
        sm.confirm_persistence_ok(o1.persistence.unwrap().committed_flush_count);

        let t1 = t0 + Duration::from_secs(3);
        let o2 = sm.toggle(t1).unwrap();
        assert_eq!(o2.snapshot.status, TimerStatus::Paused);
        assert_eq!(o2.snapshot.remaining_ms, 7_000);
        let intent2 = o2.persistence.unwrap();
        assert_eq!(
            intent2.flushes.iter().map(|f| f.elapsed_ms).sum::<u64>(),
            3_000
        );
        sm.confirm_persistence_ok(intent2.committed_flush_count);

        // Stay paused for 60s — remaining_ms must remain 7_000
        let t2 = t1 + Duration::from_secs(60);
        assert_eq!(sm.current_remaining_ms(t2), 7_000);

        // Resume at t2 and advance 2s
        sm.toggle(t2).unwrap();
        let o4 = sm.toggle(t2 + Duration::from_secs(2)).unwrap();
        assert_eq!(o4.snapshot.remaining_ms, 5_000);
        let intent4 = o4.persistence.unwrap();
        assert_eq!(
            intent4.flushes.iter().map(|f| f.elapsed_ms).sum::<u64>(),
            2_000
        );
        sm.confirm_persistence_ok(intent4.committed_flush_count);
    }

    #[test]
    fn c1_snapshot_only_failure_stays_dirty_and_schedules_exponential_backoff() {
        let mut sm =
            PomodoroStateMachine::with_retry_backoff(short_topic(false), Duration::from_secs(1));
        let t0 = Instant::now();

        // Start timer (snapshot-only commit, 0 deltas)
        let out = sm.toggle(t0).unwrap();
        assert!(out.persistence.as_ref().unwrap().flushes.is_empty());
        assert!(sm.has_pending_persistence());

        // First commit fails -> backoff = 1s, still dirty even with 0 deltas
        sm.record_persistence_error("io busy".to_string(), t0);
        assert!(sm.has_pending_persistence());
        assert_eq!(sm.next_retry_at(), Some(t0 + Duration::from_secs(1)));

        // Second failure -> backoff doubles to 2s
        sm.record_persistence_error("io busy".to_string(), t0 + Duration::from_secs(1));
        assert_eq!(sm.next_retry_at(), Some(t0 + Duration::from_secs(3)));

        // Retry intent carries the Running snapshot
        let retry = sm.build_retry_intent(t0 + Duration::from_secs(3)).unwrap();
        assert_eq!(retry.snapshot.unwrap().status, TimerStatus::Running);

        // Confirmation clears dirty flag, error, and backoff
        sm.confirm_persistence_ok(retry.committed_flush_count);
        assert!(!sm.has_pending_persistence());
        assert!(sm.next_retry_at().is_none());
    }

    #[test]
    fn c2_toggle_at_deadline_normalizes_expiration_instead_of_paused_zero_ms() {
        let mut sm = PomodoroStateMachine::new(short_topic(false));
        let t0 = Instant::now();
        sm.toggle(t0).unwrap();

        let out = sm.toggle(t0 + Duration::from_secs(10)).unwrap();
        assert_eq!(out.snapshot.status, TimerStatus::AlarmRinging);
        assert!(out.snapshot.alarm_ringing);
        assert_eq!(out.snapshot.mode, TimerMode::ShortBreak);
        assert_eq!(out.snapshot.remaining_ms, 5_000);
    }

    #[test]
    fn c3_skip_during_alarm_ringing_does_not_double_advance_cycle() {
        let mut sm = PomodoroStateMachine::new(short_topic(false));
        let t0 = Instant::now();
        sm.toggle(t0).unwrap();

        let expired = sm.tick(t0 + Duration::from_secs(10)).unwrap();
        assert_eq!(expired.snapshot.status, TimerStatus::AlarmRinging);
        assert_eq!(expired.snapshot.mode, TimerMode::ShortBreak);

        let after_skip = sm.skip(t0 + Duration::from_secs(11)).unwrap();
        assert_eq!(after_skip.snapshot.status, TimerStatus::Idle);
        assert!(!after_skip.snapshot.alarm_ringing);
        assert_eq!(after_skip.snapshot.mode, TimerMode::ShortBreak);
        assert_eq!(after_skip.snapshot.current_focus_count, 1);
    }

    #[test]
    fn a2_recovery_failure_is_fail_closed_for_all_mutations() {
        let mut sm = PomodoroStateMachine::new(short_topic(false));
        let t0 = Instant::now();
        let (outcome, _) = sm.apply_recovery(Err("corrupted sqlite".to_string()));
        assert_eq!(
            outcome,
            RecoveryOutcome::Failed("corrupted sqlite".to_string())
        );

        let (snap, intent) = sm.get_state(t0);
        assert!(snap.recovery_failed);
        assert_eq!(
            snap.last_persistence_error.as_deref(),
            Some("corrupted sqlite")
        );
        assert!(intent.is_none());

        assert!(sm.toggle(t0).is_err());
        assert!(sm.reset(t0).is_err());
        assert!(sm.undo_reset(t0).is_err());
        assert!(sm.skip(t0).is_err());
        assert!(sm.stop_alarm(t0).is_err());
        assert!(sm.set_topic(short_topic(true), t0).is_err());
        assert!(!sm.has_pending_persistence());
    }

    #[test]
    fn full_cycle_and_reset_undo_and_revision_string() {
        let mut sm = PomodoroStateMachine::new(short_topic(false));
        let t0 = Instant::now();

        assert_eq!(sm.skip(t0).unwrap().snapshot.mode, TimerMode::ShortBreak);
        assert_eq!(sm.skip(t0).unwrap().snapshot.mode, TimerMode::Focus);
        assert_eq!(sm.skip(t0).unwrap().snapshot.mode, TimerMode::LongBreak);
        assert_eq!(sm.skip(t0).unwrap().snapshot.mode, TimerMode::Focus);

        sm.toggle(t0).unwrap();
        let reset = sm.reset(t0 + Duration::from_secs(4)).unwrap();
        assert!(reset.snapshot.can_undo_reset);
        let undone = sm.undo_reset(t0 + Duration::from_secs(5)).unwrap();
        assert_eq!(undone.snapshot.remaining_ms, 6_000);

        let json = serde_json::to_string(&undone.snapshot).unwrap();
        assert!(json.contains(&format!("\"revision\":\"{}\"", undone.snapshot.revision)));
    }
}
