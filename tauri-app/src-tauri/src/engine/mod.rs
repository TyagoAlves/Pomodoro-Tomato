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

pub mod persistence;
pub mod state;
pub mod types;

use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::{mpsc, oneshot};

use persistence::EnginePersistence;
use state::{
    PersistenceIntent, PomodoroStateMachine, TransitionOutput, DEFAULT_RETRY_BASE_BACKOFF,
};
use types::{RecoveryOutcome, TimerSnapshot, TopicTimerConfig};

pub const TIMER_STATE_EVENT: &str = "timer:state";

enum EngineCommand {
    GetState {
        reply: oneshot::Sender<TimerSnapshot>,
    },
    Toggle {
        reply: oneshot::Sender<Result<TimerSnapshot, String>>,
    },
    Reset {
        reply: oneshot::Sender<Result<TimerSnapshot, String>>,
    },
    UndoReset {
        reply: oneshot::Sender<Result<TimerSnapshot, String>>,
    },
    Skip {
        reply: oneshot::Sender<Result<TimerSnapshot, String>>,
    },
    StopAlarm {
        reply: oneshot::Sender<Result<TimerSnapshot, String>>,
    },
    SetTopic {
        topic: TopicTimerConfig,
        reply: oneshot::Sender<Result<TimerSnapshot, String>>,
    },
}

/// Awaits async persistence without blocking Tokio worker threads, confirming committed
/// flushes and dirty snapshot only on `Ok(())`, or recording error + scheduling backoff (C1/A1).
/// When an active backoff deadline is in the future, new commands update state and queue deltas
/// without triggering an early retry attempt; the scheduled backoff branch flushes the latest
/// snapshot and all accumulated deltas when the deadline is reached.
async fn commit_intent(
    machine: &mut PomodoroStateMachine,
    persistence: &Arc<dyn EnginePersistence>,
    intent: Option<PersistenceIntent>,
) {
    let Some(plan) = intent else {
        return;
    };
    if let Some(deadline) = machine.next_retry_at() {
        if Instant::now() < deadline {
            return;
        }
    }
    match persistence
        .commit_checkpoint(plan.flushes, plan.snapshot)
        .await
    {
        Ok(()) => machine.confirm_persistence_ok(plan.committed_flush_count),
        Err(err) => machine.record_persistence_error(err, Instant::now()),
    }
}

async fn finish_transition<F>(
    machine: &mut PomodoroStateMachine,
    persistence: &Arc<dyn EnginePersistence>,
    result: Result<TransitionOutput, String>,
    on_snapshot: &F,
) -> Result<TimerSnapshot, String>
where
    F: Fn(&TimerSnapshot),
{
    match result {
        Ok(out) => {
            commit_intent(machine, persistence, out.persistence).await;
            let snap = machine.snapshot(Instant::now());
            on_snapshot(&snap);
            Ok(snap)
        }
        Err(err) => Err(err),
    }
}

/// Cloneable handle to the single authoritative Pomodoro actor running on Tokio.
#[derive(Clone)]
pub struct PomodoroEngineHandle {
    tx: mpsc::Sender<EngineCommand>,
}

impl PomodoroEngineHandle {
    /// Spawns the single authoritative actor using `DEFAULT_RETRY_BASE_BACKOFF` (1s).
    pub async fn spawn<F>(
        initial_topic: TopicTimerConfig,
        persistence: Arc<dyn EnginePersistence>,
        on_snapshot: F,
    ) -> (Self, RecoveryOutcome)
    where
        F: Fn(&TimerSnapshot) + Send + Sync + 'static,
    {
        Self::spawn_with_retry_backoff(
            initial_topic,
            persistence,
            DEFAULT_RETRY_BASE_BACKOFF,
            on_snapshot,
        )
        .await
    }

    /// Loads startup recovery state asynchronously and spawns a single authoritative Tokio actor
    /// with a configurable base retry backoff.
    pub async fn spawn_with_retry_backoff<F>(
        initial_topic: TopicTimerConfig,
        persistence: Arc<dyn EnginePersistence>,
        retry_base_backoff: Duration,
        on_snapshot: F,
    ) -> (Self, RecoveryOutcome)
    where
        F: Fn(&TimerSnapshot) + Send + Sync + 'static,
    {
        let (tx, mut rx) = mpsc::channel::<EngineCommand>(64);
        let initial_topic_id = initial_topic.id;
        let mut machine =
            PomodoroStateMachine::with_retry_backoff(initial_topic, retry_base_backoff);

        let mut load_result = persistence.load_snapshot().await;
        let mut recovered_topic: Option<TopicTimerConfig> = None;
        if let Ok(Some(ref saved)) = load_result {
            if saved.topic_id != initial_topic_id {
                match persistence.load_topic_config(saved.topic_id).await {
                    Ok(Some(topic_cfg)) => {
                        recovered_topic = Some(topic_cfg);
                    }
                    Ok(None) => {
                        load_result = Err(format!(
                            "Integrity error: recovered snapshot references missing topic_id {}",
                            saved.topic_id
                        ));
                    }
                    Err(err) => {
                        load_result = Err(format!(
                            "Failed to load topic config for recovered snapshot (topic_id={}): {err}",
                            saved.topic_id
                        ));
                    }
                }
            }
        }

        let (recovery_outcome, recovery_intent) =
            machine.apply_recovery_with_topic(load_result, recovered_topic);
        commit_intent(&mut machine, &persistence, recovery_intent).await;

        tokio::spawn(async move {
            loop {
                let retry_deadline = machine.next_retry_at().map(tokio::time::Instant::from_std);

                tokio::select! {
                    maybe_cmd = rx.recv() => {
                        let Some(cmd) = maybe_cmd else {
                            break;
                        };
                        let now = Instant::now();
                        match cmd {
                            EngineCommand::GetState { reply } => {
                                let (mut snap, intent) = machine.get_state(now);
                                if intent.is_some() {
                                    commit_intent(&mut machine, &persistence, intent).await;
                                    snap = machine.snapshot(Instant::now());
                                    on_snapshot(&snap);
                                }
                                let _ = reply.send(snap);
                            }
                            EngineCommand::Toggle { reply } => {
                                let res = machine.toggle(now);
                                let _ = reply.send(
                                    finish_transition(&mut machine, &persistence, res, &on_snapshot).await
                                );
                            }
                            EngineCommand::Reset { reply } => {
                                let res = machine.reset(now);
                                let _ = reply.send(
                                    finish_transition(&mut machine, &persistence, res, &on_snapshot).await
                                );
                            }
                            EngineCommand::UndoReset { reply } => {
                                let res = machine.undo_reset(now);
                                let _ = reply.send(
                                    finish_transition(&mut machine, &persistence, res, &on_snapshot).await
                                );
                            }
                            EngineCommand::Skip { reply } => {
                                let res = machine.skip(now);
                                let _ = reply.send(
                                    finish_transition(&mut machine, &persistence, res, &on_snapshot).await
                                );
                            }
                            EngineCommand::StopAlarm { reply } => {
                                let res = machine.stop_alarm(now);
                                let _ = reply.send(
                                    finish_transition(&mut machine, &persistence, res, &on_snapshot).await
                                );
                            }
                            EngineCommand::SetTopic { topic, reply } => {
                                let res = machine.set_topic(topic, now);
                                let _ = reply.send(
                                    finish_transition(&mut machine, &persistence, res, &on_snapshot).await
                                );
                            }
                        }
                    }
                    _ = tokio::time::sleep(Duration::from_millis(250)), if machine.is_running() => {
                        if let Some(out) = machine.tick(Instant::now()) {
                            commit_intent(&mut machine, &persistence, out.persistence).await;
                            let snap = machine.snapshot(Instant::now());
                            on_snapshot(&snap);
                        }
                    }
                    _ = async {
                        if let Some(deadline) = retry_deadline {
                            tokio::time::sleep_until(deadline).await;
                        }
                    }, if retry_deadline.is_some() => {
                        if let Some(intent) = machine.build_retry_intent(Instant::now()) {
                            commit_intent(&mut machine, &persistence, Some(intent)).await;
                            let snap = machine.snapshot(Instant::now());
                            on_snapshot(&snap);
                        }
                    }
                }
            }
        });

        (Self { tx }, recovery_outcome)
    }

    pub async fn get_state(&self) -> Result<TimerSnapshot, String> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(EngineCommand::GetState { reply })
            .await
            .map_err(|_| "Pomodoro engine actor is stopped".to_string())?;
        rx.await
            .map_err(|_| "Pomodoro engine actor dropped reply".to_string())
    }

    pub async fn toggle(&self) -> Result<TimerSnapshot, String> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(EngineCommand::Toggle { reply })
            .await
            .map_err(|_| "Pomodoro engine actor is stopped".to_string())?;
        rx.await
            .map_err(|_| "Pomodoro engine actor dropped reply".to_string())?
    }

    pub async fn reset(&self) -> Result<TimerSnapshot, String> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(EngineCommand::Reset { reply })
            .await
            .map_err(|_| "Pomodoro engine actor is stopped".to_string())?;
        rx.await
            .map_err(|_| "Pomodoro engine actor dropped reply".to_string())?
    }

    pub async fn undo_reset(&self) -> Result<TimerSnapshot, String> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(EngineCommand::UndoReset { reply })
            .await
            .map_err(|_| "Pomodoro engine actor is stopped".to_string())?;
        rx.await
            .map_err(|_| "Pomodoro engine actor dropped reply".to_string())?
    }

    pub async fn skip(&self) -> Result<TimerSnapshot, String> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(EngineCommand::Skip { reply })
            .await
            .map_err(|_| "Pomodoro engine actor is stopped".to_string())?;
        rx.await
            .map_err(|_| "Pomodoro engine actor dropped reply".to_string())?
    }

    pub async fn stop_alarm(&self) -> Result<TimerSnapshot, String> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(EngineCommand::StopAlarm { reply })
            .await
            .map_err(|_| "Pomodoro engine actor is stopped".to_string())?;
        rx.await
            .map_err(|_| "Pomodoro engine actor dropped reply".to_string())?
    }

    pub async fn set_topic(&self, topic: TopicTimerConfig) -> Result<TimerSnapshot, String> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(EngineCommand::SetTopic { topic, reply })
            .await
            .map_err(|_| "Pomodoro engine actor is stopped".to_string())?;
        rx.await
            .map_err(|_| "Pomodoro engine actor dropped reply".to_string())?
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::persistence::{InMemoryPersistence, NoopPersistence};
    use super::types::TimerStatus;
    use super::*;

    #[tokio::test]
    async fn single_actor_serializes_concurrent_commands_with_strict_revisions() {
        let emitted: Arc<Mutex<Vec<u64>>> = Arc::new(Mutex::new(Vec::new()));
        let emitted_clone = emitted.clone();

        let (handle, outcome) = PomodoroEngineHandle::spawn(
            TopicTimerConfig::default(),
            Arc::new(NoopPersistence),
            move |snap| {
                emitted_clone.lock().unwrap().push(snap.revision);
            },
        )
        .await;
        assert_eq!(outcome, RecoveryOutcome::CleanStart);

        let mut tasks = Vec::new();
        for _ in 0..8 {
            let h = handle.clone();
            tasks.push(tokio::spawn(async move {
                h.toggle().await.unwrap();
            }));
        }
        for t in tasks {
            t.await.unwrap();
        }

        let revisions = emitted.lock().unwrap().clone();
        assert_eq!(revisions.len(), 8);
        for window in revisions.windows(2) {
            assert!(
                window[1] > window[0],
                "revisions must be strictly increasing: {:?}",
                revisions
            );
        }

        let final_state = handle.get_state().await.unwrap();
        assert_eq!(final_state.status, TimerStatus::Paused);
    }

    #[tokio::test]
    async fn actor_retries_failed_commit_with_real_deltas_without_double_counting() {
        let store = Arc::new(InMemoryPersistence::new());
        let (handle, _) = PomodoroEngineHandle::spawn_with_retry_backoff(
            TopicTimerConfig::default(),
            store.clone(),
            Duration::from_millis(25),
            |_| {},
        )
        .await;

        // 1. Start timer cleanly
        handle.toggle().await.unwrap();
        assert_eq!(store.commit_attempts(), 1);
        assert_eq!(store.total_flushed_ms(), 0);

        // 2. Let real elapsed time accumulate (> 0ms)
        tokio::time::sleep(Duration::from_millis(45)).await;

        // 3. Inject commit failure on Pause (contains real elapsed delta!)
        store.set_fail_next_commit(Some("disk busy".to_string()));
        let paused = handle.toggle().await.unwrap();
        assert_eq!(paused.status, TimerStatus::Paused);
        assert_eq!(paused.last_persistence_error.as_deref(), Some("disk busy"));
        assert_eq!(store.failed_commits(), 1);
        assert_eq!(store.total_flushed_ms(), 0);

        // 4. Wait for automatic backoff retry in the actor (no new command needed!)
        tokio::time::sleep(Duration::from_millis(75)).await;

        // 5. Verify exact delta persisted ONCE, final Paused snapshot stored, error cleared
        assert_eq!(store.recorded_flushes().len(), 1);
        let flushed = store.total_flushed_ms();
        assert!(
            flushed >= 30,
            "expected real elapsed delta, got {flushed}ms"
        );
        assert_eq!(store.stored_snapshot().unwrap().status, TimerStatus::Paused);

        let after_retry = handle.get_state().await.unwrap();
        assert!(after_retry.last_persistence_error.is_none());

        // 6. Wait another interval and confirm no duplicate retry occurred
        let attempts_after_ok = store.commit_attempts();
        tokio::time::sleep(Duration::from_millis(60)).await;
        assert_eq!(store.commit_attempts(), attempts_after_ok);
        assert_eq!(store.recorded_flushes().len(), 1);
    }

    #[tokio::test]
    async fn actor_retries_snapshot_only_commit_failure_without_deltas() {
        let store = Arc::new(InMemoryPersistence::new());
        let (handle, _) = PomodoroEngineHandle::spawn_with_retry_backoff(
            TopicTimerConfig::default(),
            store.clone(),
            Duration::from_millis(25),
            |_| {},
        )
        .await;

        // Fail initial Idle -> Running commit (0 deltas, snapshot only)
        store.set_fail_next_commit(Some("lock timeout".to_string()));
        let started = handle.toggle().await.unwrap();
        assert_eq!(started.status, TimerStatus::Running);
        assert_eq!(
            started.last_persistence_error.as_deref(),
            Some("lock timeout")
        );
        assert!(store.stored_snapshot().is_none());

        // Automatic backoff retry persists the Running snapshot even with 0 deltas
        tokio::time::sleep(Duration::from_millis(75)).await;
        assert_eq!(
            store.stored_snapshot().unwrap().status,
            TimerStatus::Running
        );
        let state = handle.get_state().await.unwrap();
        assert!(state.last_persistence_error.is_none());
    }

    #[tokio::test]
    async fn actor_fail_closed_blocks_all_mutations_on_recovery_failure() {
        let store = Arc::new(InMemoryPersistence::with_load_error("corrupted db"));
        let (handle, outcome) = PomodoroEngineHandle::spawn_with_retry_backoff(
            TopicTimerConfig::default(),
            store.clone(),
            Duration::from_millis(20),
            |_| {},
        )
        .await;

        assert_eq!(outcome, RecoveryOutcome::Failed("corrupted db".to_string()));

        // Read-only get_state remains observable
        let snap = handle.get_state().await.unwrap();
        assert!(snap.recovery_failed);
        assert_eq!(snap.last_persistence_error.as_deref(), Some("corrupted db"));

        // Every mutating command is blocked fail-closed and produces ZERO commits
        assert!(handle.toggle().await.is_err());
        assert!(handle.reset().await.is_err());
        assert!(handle.undo_reset().await.is_err());
        assert!(handle.skip().await.is_err());
        assert!(handle.stop_alarm().await.is_err());
        assert!(handle.set_topic(TopicTimerConfig::default()).await.is_err());
        assert_eq!(store.commit_attempts(), 0);
    }

    #[tokio::test]
    async fn actor_backoff_blocks_early_retries_from_commands_and_flushes_latest_state_at_deadline()
    {
        let store = Arc::new(InMemoryPersistence::new());
        let (handle, _) = PomodoroEngineHandle::spawn_with_retry_backoff(
            TopicTimerConfig::default(),
            store.clone(),
            Duration::from_millis(120),
            |_| {},
        )
        .await;

        // 1. Initial commit fails -> schedules backoff deadline at +120ms
        store.set_fail_next_commit(Some("disk busy".to_string()));
        let started = handle.toggle().await.unwrap();
        assert_eq!(started.status, TimerStatus::Running);
        assert_eq!(store.commit_attempts(), 1);
        assert_eq!(store.failed_commits(), 1);

        // 2. Accumulate real elapsed time and issue multiple commands BEFORE backoff expires
        tokio::time::sleep(Duration::from_millis(35)).await;
        let paused = handle.toggle().await.unwrap();
        assert_eq!(paused.status, TimerStatus::Paused);
        // Must NOT trigger an early retry attempt
        assert_eq!(store.commit_attempts(), 1);

        // Issue another command (skip -> ShortBreak in Paused) and read state while in backoff
        let skipped = handle.skip().await.unwrap();
        assert_eq!(skipped.mode, types::TimerMode::ShortBreak);
        assert_eq!(skipped.status, TimerStatus::Paused);
        assert_eq!(store.commit_attempts(), 1);

        let mid_state = handle.get_state().await.unwrap();
        assert_eq!(
            mid_state.last_persistence_error.as_deref(),
            Some("disk busy")
        );
        assert_eq!(store.commit_attempts(), 1);

        // 3. Wait for scheduled backoff deadline to fire (even while Paused)
        tokio::time::sleep(Duration::from_millis(140)).await;

        // 4. Verify single scheduled retry flushed accumulated delta ONCE + latest snapshot
        assert_eq!(store.commit_attempts(), 2);
        assert_eq!(store.recorded_flushes().len(), 1);
        assert!(store.total_flushed_ms() >= 25);
        let persisted = store.stored_snapshot().unwrap();
        assert_eq!(persisted.mode, types::TimerMode::ShortBreak);
        assert_eq!(persisted.status, TimerStatus::Paused);

        let cleared = handle.get_state().await.unwrap();
        assert!(cleared.last_persistence_error.is_none());

        // 5. Confirm retry cycle ended (no further attempts)
        tokio::time::sleep(Duration::from_millis(140)).await;
        assert_eq!(store.commit_attempts(), 2);
    }
}
