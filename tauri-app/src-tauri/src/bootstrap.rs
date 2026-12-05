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

use std::sync::Arc;
use std::time::Duration;

use crate::audio::{AudioNotifier, RodioAudioEngine};
use crate::db::{
    SqliteDomainRepository, SqliteEnginePersistence, SqliteTarget, DEFAULT_DB_OP_TIMEOUT,
};
use crate::engine::persistence::EnginePersistence;
use crate::engine::state::DEFAULT_RETRY_BASE_BACKOFF;
use crate::engine::types::{RecoveryOutcome, TimerSnapshot};
use crate::engine::PomodoroEngineHandle;

pub const BOOTSTRAP_READY_TIMEOUT: Duration = Duration::from_secs(15);

pub struct RuntimeBundle {
    pub engine: PomodoroEngineHandle,
    pub repository: SqliteDomainRepository,
    pub persistence: SqliteEnginePersistence,
    pub audio: RodioAudioEngine,
    pub recovery: RecoveryOutcome,
}

pub enum BootstrapReadiness {
    Ready(RuntimeBundle),
    Failed(String),
    Timeout,
}

/// Executes the fail-closed S3.3 runtime bootstrap with an explicit readiness barrier:
/// 1. Opens and migrates SQLite on the single dedicated worker thread.
/// 2. Builds `SqliteDomainRepository` sharing the same worker.
/// 3. Loads Default topic (`id = 1`) and spawns `PomodoroEngineHandle`, awaiting recovery confirmation.
/// 4. On `Failed` or `Timeout`, explicitly shuts down AND joins both the actor task and the
///    SQLite worker OS thread before returning, guaranteeing zero orphan resources.
pub async fn bootstrap_runtime<F>(target: SqliteTarget, on_snapshot: F) -> BootstrapReadiness
where
    F: Fn(&TimerSnapshot) + Send + Sync + 'static,
{
    bootstrap_runtime_with_timeouts(
        target,
        DEFAULT_DB_OP_TIMEOUT,
        BOOTSTRAP_READY_TIMEOUT,
        None,
        on_snapshot,
    )
    .await
}

pub async fn bootstrap_runtime_with_timeouts<F>(
    target: SqliteTarget,
    db_op_timeout: Duration,
    ready_timeout: Duration,
    simulated_delay: Option<Duration>,
    on_snapshot: F,
) -> BootstrapReadiness
where
    F: Fn(&TimerSnapshot) + Send + Sync + 'static,
{
    let persistence = match SqliteEnginePersistence::open_with_timeout(target, db_op_timeout) {
        Ok(p) => p,
        Err(err) => {
            return BootstrapReadiness::Failed(format!(
                "Failed to open/migrate SQLite database during bootstrap: {err}"
            ));
        }
    };

    let repository = persistence.repository();
    let audio = RodioAudioEngine::spawn();
    let audio_arc: Arc<dyn AudioNotifier> = Arc::new(audio.clone());
    let repo_for_engine = repository.clone();
    let persistence_arc: Arc<dyn EnginePersistence> = Arc::new(persistence.clone());

    let mut init_task = tokio::spawn(async move {
        if let Some(delay) = simulated_delay {
            tokio::time::sleep(delay).await;
        }
        let default_topic = persistence_arc
            .load_topic_config(1)
            .await
            .map_err(|err| format!("Failed to load Default topic (id=1) during bootstrap: {err}"))?
            .ok_or_else(|| {
                "Integrity error: Default topic (id=1) is missing from SQLite database".to_string()
            })?;

        let (engine, recovery) = PomodoroEngineHandle::spawn_with_audio(
            default_topic,
            persistence_arc,
            DEFAULT_RETRY_BASE_BACKOFF,
            audio_arc,
            Some(repo_for_engine),
            on_snapshot,
        )
        .await;
        Ok::<(PomodoroEngineHandle, RecoveryOutcome), String>((engine, recovery))
    });

    match tokio::time::timeout(ready_timeout, &mut init_task).await {
        Ok(Ok(Ok((engine, recovery)))) => match recovery {
            RecoveryOutcome::Failed(reason) => {
                // Await confirmed shutdown of actor task, audio worker, AND SQLite worker.
                engine.shutdown_and_join().await;
                audio.shutdown_and_join().await;
                drop(repository);
                persistence.shutdown_and_join().await;
                BootstrapReadiness::Failed(format!(
                    "Startup snapshot recovery failed (fail-closed): {reason}"
                ))
            }
            RecoveryOutcome::CleanStart | RecoveryOutcome::Recovered(_) => {
                BootstrapReadiness::Ready(RuntimeBundle {
                    engine,
                    repository,
                    persistence,
                    audio,
                    recovery,
                })
            }
        },
        Ok(Ok(Err(err))) => {
            audio.shutdown_and_join().await;
            drop(repository);
            persistence.shutdown_and_join().await;
            BootstrapReadiness::Failed(err)
        }
        Ok(Err(join_err)) => {
            audio.shutdown_and_join().await;
            drop(repository);
            persistence.shutdown_and_join().await;
            BootstrapReadiness::Failed(format!(
                "Bootstrap initialization task panicked or was cancelled: {join_err}"
            ))
        }
        Err(_elapsed) => {
            init_task.abort();
            if let Ok(Ok((engine, _))) = init_task.await {
                engine.shutdown_and_join().await;
            }
            audio.shutdown_and_join().await;
            drop(repository);
            persistence.shutdown_and_join().await;
            BootstrapReadiness::Timeout
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    use chrono::{DateTime, NaiveDate, Utc};
    use rusqlite::{params, Connection};

    use super::*;
    use crate::db::migrations::initialize_and_migrate;
    use crate::db::repository::{
        resolve_period_bounds, DomainWriteError, StatsPeriod, TopicRecord, TopicUpsertInput,
    };
    use crate::engine::types::{ElapsedFlush, PersistedTimerSnapshot, TimerMode, TimerStatus};
    use crate::engine::{TopicMutationFuture, TopicMutationStore};

    fn make_temp_db(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("tomato_s3_3_{label}_{nanos}.db"))
    }

    fn cleanup_db(path: &PathBuf) {
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(format!("{}-wal", path.display()));
        let _ = std::fs::remove_file(format!("{}-shm", path.display()));
    }

    fn sample_topic_input(name: &str, focus_min: u64, session_len: u32) -> TopicUpsertInput {
        TopicUpsertInput {
            name: name.to_string(),
            color_hex: "#4C662B".to_string(),
            shape: "COOKIE_7_SIDED".to_string(),
            focus_time_ms: focus_min * 60 * 1000,
            short_break_time_ms: 5 * 60 * 1000,
            long_break_time_ms: 15 * 60 * 1000,
            session_length: session_len,
            autostart_next_session: false,
            dnd_enabled: false,
        }
    }

    fn fixed_utc(rfc3339: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(rfc3339)
            .unwrap()
            .with_timezone(&Utc)
    }

    #[tokio::test]
    async fn bootstrap_ready_and_reopen_preserves_topics_preferences_stats_and_snapshot() {
        let path = make_temp_db("reopen_full");

        // Boot 1: create custom topic, preference, stat, and running snapshot
        let coding_id = {
            let BootstrapReadiness::Ready(bundle) =
                bootstrap_runtime(SqliteTarget::File(path.clone()), |_| {}).await
            else {
                panic!("expected Ready on fresh DB");
            };

            let coding = bundle
                .repository
                .create_topic(sample_topic_input("Coding", 40, 5))
                .await
                .unwrap();
            bundle
                .repository
                .set_preference("theme.mode", "dark")
                .await
                .unwrap();
            bundle
                .repository
                .set_preference("unknown.future_key", "keep_me")
                .await
                .unwrap();

            bundle
                .engine
                .set_topic(coding.to_timer_config())
                .await
                .unwrap();
            let flush = ElapsedFlush::new(
                "b1-1".to_string(),
                "b1".to_string(),
                coding.id,
                TimerMode::Focus,
                120_000,
                fixed_utc("2026-12-04T15:00:00Z"),
                -10_800,
            );
            let snap = PersistedTimerSnapshot {
                topic_id: coding.id,
                mode: TimerMode::Focus,
                status: TimerStatus::Running,
                remaining_ms: 35 * 60 * 1000,
                total_ms: 40 * 60 * 1000,
                current_focus_count: 2,
                total_focus_count: 5,
            };
            bundle
                .persistence
                .commit_checkpoint(vec![flush], Some(snap))
                .await
                .unwrap();

            bundle.engine.shutdown_and_join().await;
            assert!(bundle.engine.is_actor_finished().await);
            bundle.persistence.shutdown_and_join().await;
            assert!(bundle.persistence.is_worker_finished());
            coding.id
        };

        // Boot 2: reopen same file and verify complete recovery + domain persistence
        {
            let BootstrapReadiness::Ready(bundle) =
                bootstrap_runtime(SqliteTarget::File(path.clone()), |_| {}).await
            else {
                panic!("expected Ready on reopen");
            };

            assert!(matches!(bundle.recovery, RecoveryOutcome::Recovered(_)));
            let state = bundle.engine.get_state().await.unwrap();
            assert_eq!(state.topic_id, coding_id);
            assert_eq!(state.topic_name, "Coding");
            assert_eq!(state.status, TimerStatus::Paused);
            assert_eq!(state.remaining_ms, 35 * 60 * 1000);

            let topics = bundle.repository.list_topics().await.unwrap();
            assert_eq!(topics.len(), 2);
            assert_eq!(topics[0].id, 1);
            assert_eq!(topics[1].id, coding_id);

            let prefs = bundle.repository.get_all_preferences().await.unwrap();
            assert_eq!(prefs.get("theme.mode").map(String::as_str), Some("dark"));
            assert_eq!(
                prefs.get("unknown.future_key").map(String::as_str),
                Some("keep_me")
            );

            let stats = bundle
                .repository
                .get_stats_range("2026-12-04", "2026-12-04", Some(coding_id))
                .await
                .unwrap();
            assert_eq!(stats.summary.total_focus_time_ms, 120_000);
            assert_eq!(stats.summary.active_days, 1);

            bundle.engine.shutdown_and_join().await;
            bundle.persistence.shutdown_and_join().await;
        }

        cleanup_db(&path);
    }

    #[tokio::test]
    async fn bootstrap_fail_closed_on_future_schema_corrupted_snapshot_and_timeout_cleans_up() {
        // 1. Future schema version -> Failed
        let future_path = make_temp_db("future");
        {
            let conn = Connection::open(&future_path).unwrap();
            conn.execute_batch(
                "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL);
                 INSERT INTO schema_migrations (version, applied_at) VALUES (99, '2026-12-04T00:00:00Z');",
            )
            .unwrap();
        }
        let res_future = bootstrap_runtime(SqliteTarget::File(future_path.clone()), |_| {}).await;
        assert!(matches!(res_future, BootstrapReadiness::Failed(_)));
        // On Windows, removing the file immediately confirms no SQLite connection handle leaked.
        std::fs::remove_file(&future_path).unwrap();

        // 2. Corrupted snapshot (missing topic_id) -> Failed + actor & worker joined
        let corrupt_path = make_temp_db("corrupt");
        {
            let mut conn = Connection::open(&corrupt_path).unwrap();
            initialize_and_migrate(&mut conn, true).unwrap();
            conn.pragma_update(None, "foreign_keys", "OFF").unwrap();
            conn.execute(
                "INSERT INTO timer_snapshot
                 (id, schema_version, topic_id, mode, status, remaining_ms, total_ms, current_focus_count, total_focus_count, saved_at_utc)
                 VALUES (1, 1, 999, 'focus', 'paused', 1000, 2000, 1, 4, '2026-12-04T00:00:00Z')",
                [],
            )
            .unwrap();
        }
        let res_corrupt = bootstrap_runtime(SqliteTarget::File(corrupt_path.clone()), |_| {}).await;
        assert!(matches!(res_corrupt, BootstrapReadiness::Failed(_)));
        std::fs::remove_file(&corrupt_path).unwrap();
        cleanup_db(&corrupt_path);

        // 3. Readiness timeout -> Timeout + init task aborted & worker OS thread joined
        let timeout_path = make_temp_db("timeout");
        let res_timeout = bootstrap_runtime_with_timeouts(
            SqliteTarget::File(timeout_path.clone()),
            DEFAULT_DB_OP_TIMEOUT,
            Duration::from_millis(25),
            Some(Duration::from_millis(120)),
            |_| {},
        )
        .await;
        assert!(matches!(res_timeout, BootstrapReadiness::Timeout));
        std::fs::remove_file(&timeout_path).unwrap();
        cleanup_db(&timeout_path);
    }

    #[tokio::test]
    async fn update_topic_coordinated_covers_inactive_idle_and_active_session_rules() {
        let BootstrapReadiness::Ready(bundle) =
            bootstrap_runtime(SqliteTarget::InMemory, |_| {}).await
        else {
            panic!("expected Ready");
        };

        let store: Arc<dyn TopicMutationStore> = Arc::new(bundle.repository.clone());
        let coding = bundle
            .repository
            .create_topic(sample_topic_input("Coding", 30, 4))
            .await
            .unwrap();

        // 1. Update inactive topic -> does not alter engine (currently on Default id=1)
        let before_rev = bundle.engine.get_state().await.unwrap().revision;
        let updated_inactive = bundle
            .engine
            .update_topic_coordinated(
                coding.id,
                sample_topic_input("Coding v2", 35, 5),
                store.clone(),
            )
            .await
            .unwrap();
        assert_eq!(updated_inactive.name, "Coding v2");
        assert_eq!(
            bundle.engine.get_state().await.unwrap().revision,
            before_rev
        );

        // 2. Select Coding (Idle) and update -> applies immediately without restarting actor
        bundle
            .engine
            .set_topic(updated_inactive.to_timer_config())
            .await
            .unwrap();
        let updated_idle = bundle
            .engine
            .update_topic_coordinated(
                coding.id,
                sample_topic_input("Coding v3", 45, 6),
                store.clone(),
            )
            .await
            .unwrap();
        assert_eq!(updated_idle.focus_time_ms, 45 * 60 * 1000);
        let idle_state = bundle.engine.get_state().await.unwrap();
        assert_eq!(idle_state.topic_name, "Coding v3");
        assert_eq!(idle_state.total_ms, 45 * 60 * 1000);
        assert_eq!(idle_state.total_focus_count, 6);

        // 3. Start session (Running), then update -> persists to SQLite, does NOT mutate active session
        bundle.engine.toggle().await.unwrap();
        let updated_running = bundle
            .engine
            .update_topic_coordinated(
                coding.id,
                sample_topic_input("Coding v4", 50, 7),
                store.clone(),
            )
            .await
            .unwrap();
        assert_eq!(updated_running.focus_time_ms, 50 * 60 * 1000);

        let running_state = bundle.engine.get_state().await.unwrap();
        assert_eq!(running_state.status, TimerStatus::Running);
        assert_eq!(running_state.total_ms, 45 * 60 * 1000);
        assert_eq!(running_state.total_focus_count, 6);

        // 4. Explicit reset to new Idle cycle -> pending_topic_config takes effect!
        let reset_state = bundle.engine.reset().await.unwrap();
        assert_eq!(reset_state.status, TimerStatus::Idle);
        assert_eq!(reset_state.topic_name, "Coding v4");
        assert_eq!(reset_state.total_ms, 50 * 60 * 1000);
        assert_eq!(reset_state.total_focus_count, 7);

        bundle.engine.shutdown_and_join().await;
        bundle.persistence.shutdown_and_join().await;
    }

    #[tokio::test]
    async fn update_topic_ambiguous_post_commit_error_returns_err_and_reconciles_state() {
        struct AmbiguousPostCommitStore {
            inner: SqliteDomainRepository,
            fail_ambiguous_next: AtomicBool,
        }

        impl TopicMutationStore for AmbiguousPostCommitStore {
            fn update_topic_record(
                &self,
                topic_id: i64,
                input: TopicUpsertInput,
            ) -> TopicMutationFuture<'_, Result<TopicRecord, DomainWriteError>> {
                let inner = self.inner.clone();
                let should_fail = self.fail_ambiguous_next.swap(false, Ordering::SeqCst);
                Box::pin(async move {
                    // SQLite commit SUCCEEDS first...
                    let committed = inner.update_topic(topic_id, input).await?;
                    // ...then simulate timeout / lost reply channel before actor receives Ok!
                    if should_fail {
                        return Err(DomainWriteError::Ambiguous(
                            "SQLite persistence operation timed out".to_string(),
                        ));
                    }
                    Ok(committed)
                })
            }

            fn delete_topic_record(
                &self,
                topic_id: i64,
            ) -> TopicMutationFuture<'_, Result<(), String>> {
                let inner = self.inner.clone();
                Box::pin(async move { inner.delete_topic(topic_id).await })
            }
        }

        let BootstrapReadiness::Ready(bundle) =
            bootstrap_runtime(SqliteTarget::InMemory, |_| {}).await
        else {
            panic!("expected Ready");
        };

        let store = Arc::new(AmbiguousPostCommitStore {
            inner: bundle.repository.clone(),
            fail_ambiguous_next: AtomicBool::new(true),
        });

        // Update active Default topic (id=1) with simulated post-commit timeout
        let err = bundle
            .engine
            .update_topic_coordinated(1, sample_topic_input("Default 50m", 50, 5), store)
            .await
            .unwrap_err();
        assert!(err.contains("timed out"));

        // Despite returning Err to IPC, the actor reconciled with SQLite and reflects 50m!
        let state = bundle.engine.get_state().await.unwrap();
        assert_eq!(state.topic_name, "Default 50m");
        assert_eq!(state.total_ms, 50 * 60 * 1000);
        assert_eq!(state.total_focus_count, 5);

        bundle.engine.shutdown_and_join().await;
        bundle.persistence.shutdown_and_join().await;
    }

    #[tokio::test]
    async fn delete_topic_enforces_triple_protection_and_serializes_with_set_topic() {
        let BootstrapReadiness::Ready(bundle) =
            bootstrap_runtime(SqliteTarget::InMemory, |_| {}).await
        else {
            panic!("expected Ready");
        };

        let store: Arc<dyn TopicMutationStore> = Arc::new(bundle.repository.clone());

        // 1. Default topic (id=1) always blocked
        assert!(bundle
            .engine
            .delete_topic_coordinated(1, store.clone())
            .await
            .is_err());

        // 2. Topic currently selected in engine (even in Idle) is blocked
        let t_active = bundle
            .repository
            .create_topic(sample_topic_input("ActiveTopic", 25, 4))
            .await
            .unwrap();
        bundle
            .engine
            .set_topic(t_active.to_timer_config())
            .await
            .unwrap();
        let err_selected = bundle
            .engine
            .delete_topic_coordinated(t_active.id, store.clone())
            .await
            .unwrap_err();
        assert!(err_selected.contains("currently selected"));

        // 3. Topic referenced by timer_snapshot is blocked even when not selected in engine
        let t_snap = bundle
            .repository
            .create_topic(sample_topic_input("SnapTopic", 25, 4))
            .await
            .unwrap();
        let snap = PersistedTimerSnapshot {
            topic_id: t_snap.id,
            mode: TimerMode::Focus,
            status: TimerStatus::Paused,
            remaining_ms: 10 * 60 * 1000,
            total_ms: 25 * 60 * 1000,
            current_focus_count: 1,
            total_focus_count: 4,
        };
        bundle
            .persistence
            .commit_checkpoint(vec![], Some(snap))
            .await
            .unwrap();
        let err_snap = bundle
            .engine
            .delete_topic_coordinated(t_snap.id, store.clone())
            .await
            .unwrap_err();
        assert!(err_snap.contains("timer snapshot"));
        // Clear snapshot
        bundle
            .persistence
            .commit_checkpoint(vec![], None)
            .await
            .unwrap();

        // 4. Concurrency: SetTopic vs DeleteTopicIfInactive serialized by actor (never inconsistent)
        let t_race = bundle
            .repository
            .create_topic(sample_topic_input("RaceTopic", 25, 4))
            .await
            .unwrap();
        let cfg_race = t_race.to_timer_config();
        let (set_res, del_res) = tokio::join!(
            bundle.engine.set_topic(cfg_race),
            bundle
                .engine
                .delete_topic_coordinated(t_race.id, store.clone())
        );
        // Either SetTopic won (so Delete MUST fail) or Delete won (so topic no longer exists).
        if del_res.is_ok() {
            assert!(bundle
                .repository
                .get_topic(t_race.id)
                .await
                .unwrap()
                .is_none());
        } else {
            assert!(set_res.is_ok());
            assert_eq!(bundle.engine.get_state().await.unwrap().topic_id, t_race.id);
        }

        // 5. Free topic deletion succeeds and cascades stats
        let t_free = bundle
            .repository
            .create_topic(sample_topic_input("FreeTopic", 25, 4))
            .await
            .unwrap();
        let flush = ElapsedFlush::new(
            "b-free-1".to_string(),
            "b-free".to_string(),
            t_free.id,
            TimerMode::Focus,
            30_000,
            fixed_utc("2026-12-04T15:00:00Z"),
            -10_800,
        );
        bundle
            .persistence
            .commit_checkpoint(vec![flush], None)
            .await
            .unwrap();
        bundle
            .engine
            .delete_topic_coordinated(t_free.id, store)
            .await
            .unwrap();
        assert!(bundle
            .repository
            .get_topic(t_free.id)
            .await
            .unwrap()
            .is_none());
        let stats_after = bundle
            .repository
            .get_stats_range("2026-12-04", "2026-12-04", Some(t_free.id))
            .await
            .unwrap();
        assert!(stats_after.daily.is_empty());

        bundle.engine.shutdown_and_join().await;
        bundle.persistence.shutdown_and_join().await;
    }

    #[tokio::test]
    async fn preferences_never_auto_write_and_preserve_unknown_keys() {
        let db = SqliteEnginePersistence::open_in_memory().unwrap();
        let repo = db.repository();

        assert_eq!(repo.get_preference("missing.key").await.unwrap(), None);
        assert!(repo.get_all_preferences().await.unwrap().is_empty());

        repo.set_preference("alarm.volume", "80").await.unwrap();
        repo.set_preference("future.unknown_pref", "enabled")
            .await
            .unwrap();

        let all = repo.get_all_preferences().await.unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all.get("alarm.volume").map(String::as_str), Some("80"));
        assert_eq!(
            all.get("future.unknown_pref").map(String::as_str),
            Some("enabled")
        );

        db.shutdown_and_join().await;
    }

    #[tokio::test]
    async fn stats_periods_sparse_daily_active_days_future_invalid_and_overflow() {
        // 1. Period bounds (2026-12-04 is a Friday -> ISO week is Mon 2026-11-30 .. Sun 2026-12-06)
        let ref_date = NaiveDate::from_ymd_opt(2026, 12, 4).unwrap();
        assert_eq!(
            resolve_period_bounds(StatsPeriod::Day, ref_date),
            (ref_date, ref_date)
        );
        assert_eq!(
            resolve_period_bounds(StatsPeriod::Week, ref_date),
            (
                NaiveDate::from_ymd_opt(2026, 11, 30).unwrap(),
                NaiveDate::from_ymd_opt(2026, 12, 6).unwrap()
            )
        );
        assert_eq!(
            resolve_period_bounds(StatsPeriod::Month, ref_date),
            (
                NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
                NaiveDate::from_ymd_opt(2026, 12, 31).unwrap()
            )
        );
        assert_eq!(
            resolve_period_bounds(StatsPeriod::Year, ref_date),
            (
                NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
                NaiveDate::from_ymd_opt(2026, 12, 31).unwrap()
            )
        );

        let path = make_temp_db("stats_full");
        let db = SqliteEnginePersistence::open_file(path.clone()).unwrap();
        let repo = db.repository();
        let t2 = repo
            .create_topic(sample_topic_input("Reading", 25, 4))
            .await
            .unwrap();

        // Two topics on 2026-12-04 (must count as 1 active_day when topic_id=None!)
        // One topic on 2026-12-01 (sparse gap on Dec 2-3 must NOT be fabricated!)
        let flushes = vec![
            ElapsedFlush::new(
                "s1".to_string(),
                "b".to_string(),
                1,
                TimerMode::Focus,
                60_000,
                fixed_utc("2026-12-04T15:00:00Z"),
                -10_800,
            ),
            ElapsedFlush::new(
                "s2".to_string(),
                "b".to_string(),
                t2.id,
                TimerMode::Focus,
                90_000,
                fixed_utc("2026-12-04T19:00:00Z"),
                -10_800,
            ),
            ElapsedFlush::new(
                "s3".to_string(),
                "b".to_string(),
                1,
                TimerMode::ShortBreak,
                30_000,
                fixed_utc("2026-12-01T15:00:00Z"),
                -10_800,
            ),
        ];
        db.commit_checkpoint(flushes, None).await.unwrap();

        let range = repo
            .get_stats_range("2026-12-01", "2026-12-06", None)
            .await
            .unwrap();
        assert_eq!(range.daily.len(), 2); // sparse: Dec 1 and Dec 4 only
        assert_eq!(range.daily[0].date, "2026-12-01");
        assert_eq!(range.daily[1].date, "2026-12-04");
        assert_eq!(range.summary.total_focus_time_ms, 150_000);
        assert_eq!(range.summary.break_time_ms, 30_000);
        assert_eq!(range.summary.active_days, 2);

        let week_summary = repo
            .get_stats_summary_at(StatsPeriod::Week, None, ref_date)
            .await
            .unwrap();
        assert_eq!(week_summary.active_days, 2);

        // Future dates -> valid, empty sparse daily, 0 ms
        let future = repo
            .get_stats_range("2099-01-01", "2099-01-31", None)
            .await
            .unwrap();
        assert!(future.daily.is_empty());
        assert_eq!(future.summary.total_focus_time_ms, 0);
        assert_eq!(future.summary.active_days, 0);

        // Inverted range and invalid date format -> rejected
        assert!(repo
            .get_stats_range("2026-12-10", "2026-12-01", None)
            .await
            .is_err());
        assert!(repo
            .get_stats_range("2026-12-4", "2026-12-06", None)
            .await
            .is_err());

        db.shutdown_and_join().await;

        // Aggregation overflow test across topics on the same day (checked_add rejects u64 overflow)
        {
            let conn = Connection::open(&path).unwrap();
            let t3_id: i64 = {
                conn.execute("INSERT INTO topic (name) VALUES ('Overflow3')", [])
                    .unwrap();
                conn.last_insert_rowid()
            };
            let huge = i64::MAX;
            conn.execute(
                "INSERT INTO stat (date, topic_id, focus_time_q1_ms, focus_time_q2_ms, focus_time_q3_ms, focus_time_q4_ms, break_time_ms)
                 VALUES ('2026-12-20', 1, ?1, ?1, ?1, ?1, 0)",
                params![huge],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO stat (date, topic_id, focus_time_q1_ms, focus_time_q2_ms, focus_time_q3_ms, focus_time_q4_ms, break_time_ms)
                 VALUES ('2026-12-20', ?2, ?1, ?1, ?1, ?1, 0)",
                params![huge, t3_id],
            )
            .unwrap();
        }
        let db2 = SqliteEnginePersistence::open_file(path.clone()).unwrap();
        let err = db2
            .repository()
            .get_stats_range("2026-12-20", "2026-12-20", None)
            .await
            .unwrap_err();
        assert!(err.contains("overflow"), "unexpected error: {err}");
        db2.shutdown_and_join().await;
        cleanup_db(&path);
    }

    #[tokio::test]
    async fn widget_settings_defaults_validation_and_persistence_work_across_reopen() {
        let path = make_temp_db("widget_settings");
        {
            let db = SqliteEnginePersistence::open_file(path.clone()).unwrap();
            let repo = db.repository();

            let defaults = repo.get_widget_settings().await.unwrap();
            assert_eq!(defaults.mode, "edit");
            assert_eq!(defaults.size_preset, "medium");
            assert!(!defaults.visible);

            let mut updated = defaults.clone();
            updated.mode = "presentation".to_string();
            updated.click_through = true;
            updated.size_preset = "large".to_string();
            updated.width = 360;
            updated.height = 175;
            updated.position_preset = "bottom_right".to_string();
            updated.visible = true;

            let saved = repo.save_widget_settings(updated.clone()).await.unwrap();
            assert_eq!(saved, updated);

            // Invalid mode rejected
            let mut bad = saved.clone();
            bad.mode = "invalid_mode".to_string();
            assert!(repo.save_widget_settings(bad).await.is_err());

            db.shutdown_and_join().await;
        }
        {
            let db2 = SqliteEnginePersistence::open_file(path.clone()).unwrap();
            let loaded = db2.repository().get_widget_settings().await.unwrap();
            assert_eq!(loaded.mode, "presentation");
            assert!(loaded.click_through);
            assert_eq!(loaded.size_preset, "large");
            assert_eq!(loaded.position_preset, "bottom_right");
            assert!(loaded.visible);
            db2.shutdown_and_join().await;
        }
        cleanup_db(&path);
    }
}
