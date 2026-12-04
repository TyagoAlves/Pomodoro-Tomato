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

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::{mpsc, oneshot, Mutex as TokioMutex};
use tokio::task::JoinHandle;

use crate::audio::{AlarmAudioSettings, AudioNotifier, NoopAudioNotifier};
use crate::db::repository::{
    DomainWriteError, SqliteDomainRepository, TopicRecord, TopicUpsertInput,
};
use persistence::EnginePersistence;
use state::{
    PersistenceIntent, PomodoroStateMachine, TransitionOutput, DEFAULT_RETRY_BASE_BACKOFF,
};
use types::{RecoveryOutcome, TimerSnapshot, TopicTimerConfig};

pub const TIMER_STATE_EVENT: &str = "timer:state";

pub type TopicMutationFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Abstraction for coordinated topic persistence executed exclusively from inside the
/// single Pomodoro actor loop (S3.3 4.1 & 4.2). Implemented by `SqliteDomainRepository`.
pub trait TopicMutationStore: Send + Sync {
    fn update_topic_record(
        &self,
        topic_id: i64,
        input: TopicUpsertInput,
    ) -> TopicMutationFuture<'_, Result<TopicRecord, DomainWriteError>>;

    fn delete_topic_record(&self, topic_id: i64) -> TopicMutationFuture<'_, Result<(), String>>;
}

impl TopicMutationStore for SqliteDomainRepository {
    fn update_topic_record(
        &self,
        topic_id: i64,
        input: TopicUpsertInput,
    ) -> TopicMutationFuture<'_, Result<TopicRecord, DomainWriteError>> {
        Box::pin(async move { self.update_topic(topic_id, input).await })
    }

    fn delete_topic_record(&self, topic_id: i64) -> TopicMutationFuture<'_, Result<(), String>> {
        Box::pin(async move { self.delete_topic(topic_id).await })
    }
}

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
    UpdateTopic {
        topic_id: i64,
        input: TopicUpsertInput,
        store: Arc<dyn TopicMutationStore>,
        reply: oneshot::Sender<Result<TopicRecord, String>>,
    },
    DeleteTopicIfInactive {
        topic_id: i64,
        store: Arc<dyn TopicMutationStore>,
        reply: oneshot::Sender<Result<(), String>>,
    },
    PreviewAlarm {
        settings: AlarmAudioSettings,
        reply: oneshot::Sender<Result<(), String>>,
    },
    Shutdown {
        reply: oneshot::Sender<()>,
    },
}

/// Synchronizes native audio playback whenever the authoritative engine enters or exits
/// `AlarmRinging`, reading persisted alarm preferences without writing defaults to SQLite.
async fn sync_alarm_audio(
    was_ringing: &mut bool,
    is_ringing: bool,
    audio: &Arc<dyn AudioNotifier>,
    prefs_repo: &Option<SqliteDomainRepository>,
) {
    if !*was_ringing && is_ringing {
        let settings = match prefs_repo {
            Some(repo) => match repo.get_all_preferences().await {
                Ok(map) => AlarmAudioSettings::from_preferences(&map),
                Err(_) => AlarmAudioSettings::default(),
            },
            None => AlarmAudioSettings::default(),
        };
        audio.play_session_alarm(settings);
    } else if *was_ringing && !is_ringing {
        audio.stop_session_alarm();
    }
    *was_ringing = is_ringing;
}

/// Reconciles in-memory topic config with SQLite when a prior `update_topic` failed with an
/// ambiguous result (timeout, dropped reply, or unexpected worker termination).
async fn reconcile_pending_topic<F>(
    machine: &mut PomodoroStateMachine,
    persistence: &Arc<dyn EnginePersistence>,
    pending_reconcile_topic: &mut Option<i64>,
    affected_topic_id: Option<i64>,
    on_snapshot: &F,
) -> Result<(), String>
where
    F: Fn(&TimerSnapshot),
{
    let Some(tid) = *pending_reconcile_topic else {
        return Ok(());
    };

    let conflicts = match affected_topic_id {
        Some(target) => target == tid || machine.topic_id() == tid,
        None => machine.topic_id() == tid,
    };
    if !conflicts {
        return Ok(());
    }

    match persistence.load_topic_config(tid).await {
        Ok(Some(persisted_cfg)) => {
            *pending_reconcile_topic = None;
            if let Some(snap) = machine.apply_updated_topic_config(persisted_cfg, Instant::now()) {
                on_snapshot(&snap);
            }
            Ok(())
        }
        Ok(None) => Err(format!(
            "Reconciliation failed: topic {tid} no longer exists in SQLite after ambiguous update"
        )),
        Err(err) => Err(format!(
            "Cannot proceed: topic {tid} requires reconciliation after ambiguous update ({err})"
        )),
    }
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
    actor_join: Arc<TokioMutex<Option<JoinHandle<()>>>>,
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
        Self::spawn_with_audio(
            initial_topic,
            persistence,
            retry_base_backoff,
            Arc::new(NoopAudioNotifier),
            None,
            on_snapshot,
        )
        .await
    }

    /// Spawns the single authoritative Tokio actor wired with an `AudioNotifier` and optional
    /// preferences repository for reading alarm settings on `AlarmRinging`.
    pub async fn spawn_with_audio<F>(
        initial_topic: TopicTimerConfig,
        persistence: Arc<dyn EnginePersistence>,
        retry_base_backoff: Duration,
        audio: Arc<dyn AudioNotifier>,
        prefs_repo: Option<SqliteDomainRepository>,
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

        let join_handle = tokio::spawn(async move {
            let mut pending_reconcile_topic: Option<i64> = None;
            let mut was_alarm_ringing = false;
            loop {
                let retry_deadline = machine.next_retry_at().map(tokio::time::Instant::from_std);

                tokio::select! {
                    maybe_cmd = rx.recv() => {
                        let Some(cmd) = maybe_cmd else {
                            audio.stop_session_alarm();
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
                                sync_alarm_audio(&mut was_alarm_ringing, snap.alarm_ringing, &audio, &prefs_repo).await;
                                let _ = reply.send(snap);
                            }
                            EngineCommand::Toggle { reply } => {
                                if let Err(err) = reconcile_pending_topic(
                                    &mut machine,
                                    &persistence,
                                    &mut pending_reconcile_topic,
                                    None,
                                    &on_snapshot,
                                )
                                .await
                                {
                                    let _ = reply.send(Err(err));
                                    continue;
                                }
                                let res = machine.toggle(now);
                                let out = finish_transition(&mut machine, &persistence, res, &on_snapshot).await;
                                if let Ok(ref snap) = out {
                                    sync_alarm_audio(&mut was_alarm_ringing, snap.alarm_ringing, &audio, &prefs_repo).await;
                                }
                                let _ = reply.send(out);
                            }
                            EngineCommand::Reset { reply } => {
                                if let Err(err) = reconcile_pending_topic(
                                    &mut machine,
                                    &persistence,
                                    &mut pending_reconcile_topic,
                                    None,
                                    &on_snapshot,
                                )
                                .await
                                {
                                    let _ = reply.send(Err(err));
                                    continue;
                                }
                                let res = machine.reset(now);
                                let out = finish_transition(&mut machine, &persistence, res, &on_snapshot).await;
                                if let Ok(ref snap) = out {
                                    sync_alarm_audio(&mut was_alarm_ringing, snap.alarm_ringing, &audio, &prefs_repo).await;
                                }
                                let _ = reply.send(out);
                            }
                            EngineCommand::UndoReset { reply } => {
                                if let Err(err) = reconcile_pending_topic(
                                    &mut machine,
                                    &persistence,
                                    &mut pending_reconcile_topic,
                                    None,
                                    &on_snapshot,
                                )
                                .await
                                {
                                    let _ = reply.send(Err(err));
                                    continue;
                                }
                                let res = machine.undo_reset(now);
                                let out = finish_transition(&mut machine, &persistence, res, &on_snapshot).await;
                                if let Ok(ref snap) = out {
                                    sync_alarm_audio(&mut was_alarm_ringing, snap.alarm_ringing, &audio, &prefs_repo).await;
                                }
                                let _ = reply.send(out);
                            }
                            EngineCommand::Skip { reply } => {
                                if let Err(err) = reconcile_pending_topic(
                                    &mut machine,
                                    &persistence,
                                    &mut pending_reconcile_topic,
                                    None,
                                    &on_snapshot,
                                )
                                .await
                                {
                                    let _ = reply.send(Err(err));
                                    continue;
                                }
                                let res = machine.skip(now);
                                let out = finish_transition(&mut machine, &persistence, res, &on_snapshot).await;
                                if let Ok(ref snap) = out {
                                    sync_alarm_audio(&mut was_alarm_ringing, snap.alarm_ringing, &audio, &prefs_repo).await;
                                }
                                let _ = reply.send(out);
                            }
                            EngineCommand::StopAlarm { reply } => {
                                if let Err(err) = reconcile_pending_topic(
                                    &mut machine,
                                    &persistence,
                                    &mut pending_reconcile_topic,
                                    None,
                                    &on_snapshot,
                                )
                                .await
                                {
                                    let _ = reply.send(Err(err));
                                    continue;
                                }
                                let res = machine.stop_alarm(now);
                                let out = finish_transition(&mut machine, &persistence, res, &on_snapshot).await;
                                if let Ok(ref snap) = out {
                                    sync_alarm_audio(&mut was_alarm_ringing, snap.alarm_ringing, &audio, &prefs_repo).await;
                                }
                                let _ = reply.send(out);
                            }
                            EngineCommand::SetTopic { topic, reply } => {
                                if let Err(err) = reconcile_pending_topic(
                                    &mut machine,
                                    &persistence,
                                    &mut pending_reconcile_topic,
                                    Some(topic.id),
                                    &on_snapshot,
                                )
                                .await
                                {
                                    let _ = reply.send(Err(err));
                                    continue;
                                }
                                let res = machine.set_topic(topic, now);
                                let out = finish_transition(&mut machine, &persistence, res, &on_snapshot).await;
                                if let Ok(ref snap) = out {
                                    sync_alarm_audio(&mut was_alarm_ringing, snap.alarm_ringing, &audio, &prefs_repo).await;
                                }
                                let _ = reply.send(out);
                            }
                            EngineCommand::UpdateTopic {
                                topic_id,
                                input,
                                store,
                                reply,
                            } => {
                                if let Err(err) = reconcile_pending_topic(
                                    &mut machine,
                                    &persistence,
                                    &mut pending_reconcile_topic,
                                    Some(topic_id),
                                    &on_snapshot,
                                )
                                .await
                                {
                                    let _ = reply.send(Err(err));
                                    continue;
                                }
                                match store.update_topic_record(topic_id, input).await {
                                    Ok(record) => {
                                        if let Some(snap) = machine.apply_updated_topic_config(
                                            record.to_timer_config(),
                                            Instant::now(),
                                        ) {
                                            on_snapshot(&snap);
                                        }
                                        let _ = reply.send(Ok(record));
                                    }
                                    Err(DomainWriteError::Deterministic(err)) => {
                                        let _ = reply.send(Err(err));
                                    }
                                    Err(DomainWriteError::Ambiguous(err)) => {
                                        pending_reconcile_topic = Some(topic_id);
                                        let _ = reconcile_pending_topic(
                                            &mut machine,
                                            &persistence,
                                            &mut pending_reconcile_topic,
                                            Some(topic_id),
                                            &on_snapshot,
                                        )
                                        .await;
                                        let _ = reply.send(Err(err));
                                    }
                                }
                            }
                            EngineCommand::DeleteTopicIfInactive {
                                topic_id,
                                store,
                                reply,
                            } => {
                                if topic_id == 1 {
                                    let _ = reply.send(Err(
                                        "Default topic (id=1) cannot be deleted".to_string(),
                                    ));
                                    continue;
                                }
                                if let Err(err) = reconcile_pending_topic(
                                    &mut machine,
                                    &persistence,
                                    &mut pending_reconcile_topic,
                                    Some(topic_id),
                                    &on_snapshot,
                                )
                                .await
                                {
                                    let _ = reply.send(Err(err));
                                    continue;
                                }
                                if machine.topic_id() == topic_id {
                                    let _ = reply.send(Err(format!(
                                        "Topic {topic_id} cannot be deleted while it is currently selected in the timer"
                                    )));
                                    continue;
                                }
                                let res = store.delete_topic_record(topic_id).await;
                                let _ = reply.send(res);
                            }
                            EngineCommand::PreviewAlarm { settings, reply } => {
                                let snap = machine.snapshot(now);
                                if snap.alarm_ringing {
                                    let _ = reply.send(Err(
                                        "Cannot preview alarm while session alarm is ringing"
                                            .to_string(),
                                    ));
                                    continue;
                                }
                                let res = audio.preview_alarm(settings).await;
                                let _ = reply.send(res);
                            }
                            EngineCommand::Shutdown { reply } => {
                                audio.stop_session_alarm();
                                let _ = reply.send(());
                                break;
                            }
                        }
                    }
                    _ = tokio::time::sleep(Duration::from_millis(250)), if machine.is_running() => {
                        if let Some(out) = machine.tick(Instant::now()) {
                            commit_intent(&mut machine, &persistence, out.persistence).await;
                            let snap = machine.snapshot(Instant::now());
                            on_snapshot(&snap);
                            sync_alarm_audio(&mut was_alarm_ringing, snap.alarm_ringing, &audio, &prefs_repo).await;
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

        (
            Self {
                tx,
                actor_join: Arc::new(TokioMutex::new(Some(join_handle))),
            },
            recovery_outcome,
        )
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

    /// Coordinated topic update serialized exclusively through the Pomodoro actor (S3.3 4.1).
    pub async fn update_topic_coordinated(
        &self,
        topic_id: i64,
        input: TopicUpsertInput,
        store: Arc<dyn TopicMutationStore>,
    ) -> Result<TopicRecord, String> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(EngineCommand::UpdateTopic {
                topic_id,
                input,
                store,
                reply,
            })
            .await
            .map_err(|_| "Pomodoro engine actor is stopped".to_string())?;
        rx.await
            .map_err(|_| "Pomodoro engine actor dropped reply".to_string())?
    }

    /// Coordinated topic deletion serialized exclusively through the Pomodoro actor (S3.3 4.2).
    pub async fn delete_topic_coordinated(
        &self,
        topic_id: i64,
        store: Arc<dyn TopicMutationStore>,
    ) -> Result<(), String> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(EngineCommand::DeleteTopicIfInactive {
                topic_id,
                store,
                reply,
            })
            .await
            .map_err(|_| "Pomodoro engine actor is stopped".to_string())?;
        rx.await
            .map_err(|_| "Pomodoro engine actor dropped reply".to_string())?
    }

    /// Coordinated alarm preview routed through the actor so it is blocked during `AlarmRinging`.
    pub async fn preview_alarm(&self, settings: AlarmAudioSettings) -> Result<(), String> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(EngineCommand::PreviewAlarm { settings, reply })
            .await
            .map_err(|_| "Pomodoro engine actor is stopped".to_string())?;
        rx.await
            .map_err(|_| "Pomodoro engine actor dropped reply".to_string())?
    }

    /// Requests actor termination and awaits confirmation that the Tokio actor task has exited.
    pub async fn shutdown_and_join(&self) {
        let (reply, rx) = oneshot::channel();
        let _ = self.tx.send(EngineCommand::Shutdown { reply }).await;
        let _ = rx.await;

        let handle_opt = self.actor_join.lock().await.take();
        if let Some(handle) = handle_opt {
            let _ = handle.await;
        }
    }

    #[cfg(test)]
    pub(crate) async fn is_actor_finished(&self) -> bool {
        let guard = self.actor_join.lock().await;
        match guard.as_ref() {
            None => true,
            Some(h) => h.is_finished(),
        }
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
