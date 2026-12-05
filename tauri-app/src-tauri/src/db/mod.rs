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

pub mod migrations;
pub mod repository;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use tokio::sync::{mpsc, oneshot};

use crate::engine::persistence::{EnginePersistence, PersistenceFuture};
use crate::engine::types::{
    ElapsedFlush, PersistedTimerSnapshot, StatBucket, TimerMode, TimerStatus, TopicTimerConfig,
};
use migrations::{initialize_and_migrate, TIMER_SNAPSHOT_SCHEMA_VERSION};
pub use repository::{
    DailyStatAggregate, DomainWriteError, SqliteDomainRepository, StatsPeriod, StatsRangeResult,
    StatsSummary, TopicRecord, TopicUpsertInput, WidgetSettingsRecord,
};

pub const DEFAULT_DB_OP_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone)]
pub enum SqliteTarget {
    InMemory,
    File(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailyStatRow {
    pub date: String,
    pub topic_id: i64,
    pub focus_time_q1_ms: u64,
    pub focus_time_q2_ms: u64,
    pub focus_time_q3_ms: u64,
    pub focus_time_q4_ms: u64,
    pub break_time_ms: u64,
}

pub(crate) enum DbCommand {
    CommitCheckpoint {
        flushes: Vec<ElapsedFlush>,
        snapshot: Option<PersistedTimerSnapshot>,
        reply: oneshot::Sender<Result<(), String>>,
    },
    LoadSnapshot {
        reply: oneshot::Sender<Result<Option<PersistedTimerSnapshot>, String>>,
    },
    LoadTopicConfig {
        topic_id: i64,
        reply: oneshot::Sender<Result<Option<TopicTimerConfig>, String>>,
    },
    ListTopics {
        reply: oneshot::Sender<Result<Vec<TopicRecord>, String>>,
    },
    GetTopic {
        topic_id: i64,
        reply: oneshot::Sender<Result<Option<TopicRecord>, String>>,
    },
    CreateTopicRecord {
        input: TopicUpsertInput,
        reply: oneshot::Sender<Result<TopicRecord, String>>,
    },
    UpdateTopicRecord {
        topic_id: i64,
        input: TopicUpsertInput,
        reply: oneshot::Sender<Result<TopicRecord, String>>,
    },
    GetPreference {
        key: String,
        reply: oneshot::Sender<Result<Option<String>, String>>,
    },
    GetAllPreferences {
        reply: oneshot::Sender<Result<BTreeMap<String, String>, String>>,
    },
    SetPreference {
        key: String,
        value: String,
        reply: oneshot::Sender<Result<(), String>>,
    },
    CreateTopic {
        name: String,
        reply: oneshot::Sender<Result<i64, String>>,
    },
    CreateTopicWithConfig {
        config: TopicTimerConfig,
        reply: oneshot::Sender<Result<i64, String>>,
    },
    DeleteTopic {
        topic_id: i64,
        reply: oneshot::Sender<Result<(), String>>,
    },
    GetStat {
        date: String,
        topic_id: i64,
        reply: oneshot::Sender<Result<Option<DailyStatRow>, String>>,
    },
    GetStatsRange {
        start_date: String,
        end_date: String,
        topic_id: Option<i64>,
        reply: oneshot::Sender<Result<StatsRangeResult, String>>,
    },
    GetWidgetSettings {
        reply: oneshot::Sender<Result<WidgetSettingsRecord, String>>,
    },
    SaveWidgetSettings {
        settings: WidgetSettingsRecord,
        reply: oneshot::Sender<Result<WidgetSettingsRecord, String>>,
    },
    CountAppliedFlushes {
        reply: oneshot::Sender<Result<i64, String>>,
    },
    Shutdown {
        reply: oneshot::Sender<()>,
    },
    #[cfg(test)]
    SimulateSlowOp {
        delay: Duration,
        reply: oneshot::Sender<Result<(), String>>,
    },
    #[cfg(test)]
    ForceShutdown {
        reply: oneshot::Sender<()>,
    },
}

/// Concrete asynchronous `EnginePersistence` backed by a dedicated OS thread owning
/// a single `rusqlite::Connection`. Never blocks Tokio worker threads.
#[derive(Clone)]
pub struct SqliteEnginePersistence {
    tx: mpsc::Sender<DbCommand>,
    op_timeout: Duration,
    worker_join: Arc<Mutex<Option<JoinHandle<()>>>>,
}

impl SqliteEnginePersistence {
    pub fn open_file(path: PathBuf) -> Result<Self, String> {
        Self::open_with_timeout(SqliteTarget::File(path), DEFAULT_DB_OP_TIMEOUT)
    }

    pub fn open_in_memory() -> Result<Self, String> {
        Self::open_with_timeout(SqliteTarget::InMemory, DEFAULT_DB_OP_TIMEOUT)
    }

    pub fn open_with_timeout(target: SqliteTarget, op_timeout: Duration) -> Result<Self, String> {
        let (tx, mut rx) = mpsc::channel::<DbCommand>(64);
        let (init_tx, init_rx) = std::sync::mpsc::channel::<Result<(), String>>();

        let handle = std::thread::Builder::new()
            .name("tomato-sqlite-worker".to_string())
            .spawn(move || {
                let open_res = (|| -> Result<Connection, String> {
                    let (mut conn, is_file_backed) = match target {
                        SqliteTarget::InMemory => (
                            Connection::open_in_memory()
                                .map_err(|e| format!("Failed to open in-memory SQLite: {e}"))?,
                            false,
                        ),
                        SqliteTarget::File(ref path) => {
                            if let Some(parent) = path.parent() {
                                if !parent.as_os_str().is_empty() {
                                    std::fs::create_dir_all(parent).map_err(|e| {
                                        format!("Failed to create SQLite directory: {e}")
                                    })?;
                                }
                            }
                            (
                                Connection::open(path)
                                    .map_err(|e| format!("Failed to open SQLite file: {e}"))?,
                                true,
                            )
                        }
                    };
                    initialize_and_migrate(&mut conn, is_file_backed)?;
                    Ok(conn)
                })();

                let mut conn = match open_res {
                    Ok(c) => {
                        let _ = init_tx.send(Ok(()));
                        c
                    }
                    Err(err) => {
                        let _ = init_tx.send(Err(err));
                        return;
                    }
                };

                while let Some(cmd) = rx.blocking_recv() {
                    match cmd {
                        DbCommand::CommitCheckpoint {
                            flushes,
                            snapshot,
                            reply,
                        } => {
                            let res = handle_commit_checkpoint(&mut conn, &flushes, snapshot);
                            let _ = reply.send(res);
                        }
                        DbCommand::LoadSnapshot { reply } => {
                            let res = handle_load_snapshot(&conn);
                            let _ = reply.send(res);
                        }
                        DbCommand::LoadTopicConfig { topic_id, reply } => {
                            let res = handle_load_topic_config(&conn, topic_id);
                            let _ = reply.send(res);
                        }
                        DbCommand::ListTopics { reply } => {
                            let res = handle_list_topics(&conn);
                            let _ = reply.send(res);
                        }
                        DbCommand::GetTopic { topic_id, reply } => {
                            let res = handle_get_topic(&conn, topic_id);
                            let _ = reply.send(res);
                        }
                        DbCommand::CreateTopicRecord { input, reply } => {
                            let res = handle_create_topic_record(&mut conn, &input);
                            let _ = reply.send(res);
                        }
                        DbCommand::UpdateTopicRecord {
                            topic_id,
                            input,
                            reply,
                        } => {
                            let res = handle_update_topic_record(&mut conn, topic_id, &input);
                            let _ = reply.send(res);
                        }
                        DbCommand::GetPreference { key, reply } => {
                            let res = handle_get_preference(&conn, &key);
                            let _ = reply.send(res);
                        }
                        DbCommand::GetAllPreferences { reply } => {
                            let res = handle_get_all_preferences(&conn);
                            let _ = reply.send(res);
                        }
                        DbCommand::SetPreference { key, value, reply } => {
                            let res = handle_set_preference(&mut conn, &key, &value);
                            let _ = reply.send(res);
                        }
                        DbCommand::CreateTopic { name, reply } => {
                            let res = handle_create_topic(&conn, &name);
                            let _ = reply.send(res);
                        }
                        DbCommand::CreateTopicWithConfig { config, reply } => {
                            let res = handle_create_topic_with_config(&conn, &config);
                            let _ = reply.send(res);
                        }
                        DbCommand::DeleteTopic { topic_id, reply } => {
                            let res = handle_delete_topic(&mut conn, topic_id);
                            let _ = reply.send(res);
                        }
                        DbCommand::GetStat {
                            date,
                            topic_id,
                            reply,
                        } => {
                            let res = handle_get_stat(&conn, &date, topic_id);
                            let _ = reply.send(res);
                        }
                        DbCommand::GetStatsRange {
                            start_date,
                            end_date,
                            topic_id,
                            reply,
                        } => {
                            let res =
                                handle_get_stats_range(&conn, &start_date, &end_date, topic_id);
                            let _ = reply.send(res);
                        }
                        DbCommand::GetWidgetSettings { reply } => {
                            let res = handle_get_widget_settings(&conn);
                            let _ = reply.send(res);
                        }
                        DbCommand::SaveWidgetSettings { settings, reply } => {
                            let res = handle_save_widget_settings(&mut conn, &settings);
                            let _ = reply.send(res);
                        }
                        DbCommand::CountAppliedFlushes { reply } => {
                            let res = conn
                                .query_row("SELECT COUNT(*) FROM applied_flush", [], |r| r.get(0))
                                .map_err(|e| format!("Failed to count applied_flush: {e}"));
                            let _ = reply.send(res);
                        }
                        DbCommand::Shutdown { reply } => {
                            let _ = reply.send(());
                            break;
                        }
                        #[cfg(test)]
                        DbCommand::SimulateSlowOp { delay, reply } => {
                            std::thread::sleep(delay);
                            let _ = reply.send(Ok(()));
                        }
                        #[cfg(test)]
                        DbCommand::ForceShutdown { reply } => {
                            let _ = reply.send(());
                            break;
                        }
                    }
                }
            })
            .map_err(|e| format!("Failed to spawn tomato-sqlite-worker thread: {e}"))?;

        match init_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                tx,
                op_timeout,
                worker_join: Arc::new(Mutex::new(Some(handle))),
            }),
            Ok(Err(err)) => {
                let _ = handle.join();
                Err(err)
            }
            Err(_) => {
                let _ = handle.join();
                Err("SQLite persistence worker terminated during startup".to_string())
            }
        }
    }

    /// Returns a domain repository sharing the exact same dedicated SQLite worker thread.
    pub fn repository(&self) -> SqliteDomainRepository {
        SqliteDomainRepository::new(self.tx.clone(), self.op_timeout)
    }

    /// Requests immediate worker loop termination and awaits confirmation that the OS thread
    /// (and its exclusive `rusqlite::Connection`) has fully exited.
    pub async fn shutdown_and_join(&self) {
        let (reply, rx) = oneshot::channel();
        let _ = self.tx.send(DbCommand::Shutdown { reply }).await;
        let _ = rx.await;

        let handle_opt = self.worker_join.lock().ok().and_then(|mut g| g.take());
        if let Some(handle) = handle_opt {
            let _ = tokio::task::spawn_blocking(move || {
                let _ = handle.join();
            })
            .await;
        }
    }

    #[cfg(test)]
    pub(crate) fn is_worker_finished(&self) -> bool {
        match self.worker_join.lock() {
            Ok(guard) => match guard.as_ref() {
                None => true,
                Some(h) => h.is_finished(),
            },
            Err(_) => true,
        }
    }

    pub(crate) async fn execute<T>(
        tx: mpsc::Sender<DbCommand>,
        op_timeout: Duration,
        build_cmd: impl FnOnce(oneshot::Sender<Result<T, String>>) -> DbCommand,
    ) -> Result<T, String> {
        let (reply, rx) = oneshot::channel();
        let cmd = build_cmd(reply);

        tokio::time::timeout(op_timeout, async move {
            tx.send(cmd)
                .await
                .map_err(|_| "SQLite persistence worker terminated unexpectedly".to_string())?;
            rx.await
                .map_err(|_| "SQLite persistence worker terminated unexpectedly".to_string())?
        })
        .await
        .map_err(|_| "SQLite persistence operation timed out".to_string())?
    }

    pub(crate) async fn execute_classified<T>(
        tx: mpsc::Sender<DbCommand>,
        op_timeout: Duration,
        build_cmd: impl FnOnce(oneshot::Sender<Result<T, String>>) -> DbCommand,
    ) -> Result<T, DomainWriteError> {
        let (reply, rx) = oneshot::channel();
        let cmd = build_cmd(reply);

        let waited = tokio::time::timeout(op_timeout, async move {
            tx.send(cmd).await.map_err(|_| {
                DomainWriteError::Ambiguous(
                    "SQLite persistence worker terminated unexpectedly".to_string(),
                )
            })?;
            let worker_res = rx.await.map_err(|_| {
                DomainWriteError::Ambiguous(
                    "SQLite persistence worker terminated unexpectedly".to_string(),
                )
            })?;
            worker_res.map_err(DomainWriteError::Deterministic)
        })
        .await;

        match waited {
            Ok(inner) => inner,
            Err(_) => Err(DomainWriteError::Ambiguous(
                "SQLite persistence operation timed out".to_string(),
            )),
        }
    }

    pub async fn get_preference(&self, key: impl Into<String>) -> Result<Option<String>, String> {
        let key = key.into();
        Self::execute(self.tx.clone(), self.op_timeout, |reply| {
            DbCommand::GetPreference { key, reply }
        })
        .await
    }

    pub async fn create_topic(&self, name: impl Into<String>) -> Result<i64, String> {
        let name = name.into();
        Self::execute(self.tx.clone(), self.op_timeout, |reply| {
            DbCommand::CreateTopic { name, reply }
        })
        .await
    }

    pub async fn create_topic_with_config(&self, config: TopicTimerConfig) -> Result<i64, String> {
        Self::execute(self.tx.clone(), self.op_timeout, |reply| {
            DbCommand::CreateTopicWithConfig { config, reply }
        })
        .await
    }

    pub async fn delete_topic(&self, topic_id: i64) -> Result<(), String> {
        Self::execute(self.tx.clone(), self.op_timeout, |reply| {
            DbCommand::DeleteTopic { topic_id, reply }
        })
        .await
    }

    pub async fn get_stat(
        &self,
        date: impl Into<String>,
        topic_id: i64,
    ) -> Result<Option<DailyStatRow>, String> {
        let date = date.into();
        Self::execute(self.tx.clone(), self.op_timeout, |reply| {
            DbCommand::GetStat {
                date,
                topic_id,
                reply,
            }
        })
        .await
    }

    pub async fn count_applied_flushes(&self) -> Result<i64, String> {
        Self::execute(self.tx.clone(), self.op_timeout, |reply| {
            DbCommand::CountAppliedFlushes { reply }
        })
        .await
    }
}

impl EnginePersistence for SqliteEnginePersistence {
    fn commit_checkpoint(
        &self,
        flushes: Vec<ElapsedFlush>,
        snapshot: Option<PersistedTimerSnapshot>,
    ) -> PersistenceFuture<'_, ()> {
        let tx = self.tx.clone();
        let timeout = self.op_timeout;
        Box::pin(async move {
            Self::execute(tx, timeout, |reply| DbCommand::CommitCheckpoint {
                flushes,
                snapshot,
                reply,
            })
            .await
        })
    }

    fn load_snapshot(&self) -> PersistenceFuture<'_, Option<PersistedTimerSnapshot>> {
        let tx = self.tx.clone();
        let timeout = self.op_timeout;
        Box::pin(async move {
            Self::execute(tx, timeout, |reply| DbCommand::LoadSnapshot { reply }).await
        })
    }

    fn load_topic_config(&self, topic_id: i64) -> PersistenceFuture<'_, Option<TopicTimerConfig>> {
        let tx = self.tx.clone();
        let timeout = self.op_timeout;
        Box::pin(async move {
            Self::execute(tx, timeout, |reply| DbCommand::LoadTopicConfig {
                topic_id,
                reply,
            })
            .await
        })
    }
}

fn to_sqlite_i64(value: u64, field: &str) -> Result<i64, String> {
    i64::try_from(value)
        .map_err(|_| format!("Integrity error: {field} ({value}) exceeds SQLite i64::MAX"))
}

fn from_sqlite_u64(value: i64, field: &str) -> Result<u64, String> {
    u64::try_from(value)
        .map_err(|_| format!("Integrity error: {field} ({value}) cannot be negative"))
}

fn from_sqlite_u64_positive(value: i64, field: &str) -> Result<u64, String> {
    if value <= 0 {
        return Err(format!(
            "Integrity error: {field} ({value}) must be strictly positive"
        ));
    }
    u64::try_from(value).map_err(|_| format!("Integrity error: {field} ({value}) out of u64 range"))
}

fn from_sqlite_u32_min1(value: i64, field: &str) -> Result<u32, String> {
    if value < 1 {
        return Err(format!("Integrity error: {field} ({value}) must be >= 1"));
    }
    u32::try_from(value).map_err(|_| format!("Integrity error: {field} ({value}) exceeds u32::MAX"))
}

fn handle_commit_checkpoint(
    conn: &mut Connection,
    flushes: &[ElapsedFlush],
    snapshot: Option<PersistedTimerSnapshot>,
) -> Result<(), String> {
    // B1/B2: Validate every flush and snapshot field BEFORE starting the SQLite transaction.
    for flush in flushes {
        flush.validate()?;
    }

    let validated_snapshot = match snapshot {
        Some(snap) => {
            if snap.total_ms == 0 {
                return Err("Integrity error: snapshot total_ms cannot be zero".to_string());
            }
            if snap.remaining_ms > snap.total_ms {
                return Err(format!(
                    "Integrity error: snapshot remaining_ms ({}) > total_ms ({})",
                    snap.remaining_ms, snap.total_ms
                ));
            }
            if snap.current_focus_count < 1 || snap.total_focus_count < 1 {
                return Err("Integrity error: snapshot focus counts must be >= 1".to_string());
            }
            if snap.current_focus_count > snap.total_focus_count {
                return Err(format!(
                    "Integrity error: snapshot current_focus_count ({}) > total_focus_count ({})",
                    snap.current_focus_count, snap.total_focus_count
                ));
            }
            let remaining_i64 = to_sqlite_i64(snap.remaining_ms, "snapshot.remaining_ms")?;
            let total_i64 = to_sqlite_i64(snap.total_ms, "snapshot.total_ms")?;
            let current_cnt_i64 = i64::from(snap.current_focus_count);
            let total_cnt_i64 = i64::from(snap.total_focus_count);
            Some((
                snap,
                remaining_i64,
                total_i64,
                current_cnt_i64,
                total_cnt_i64,
            ))
        }
        None => None,
    };

    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| format!("Failed to begin SQLite transaction: {e}"))?;

    let now_utc = Utc::now().to_rfc3339();

    for flush in flushes {
        if flush.elapsed_ms == 0 {
            continue;
        }

        let elapsed_i64 = to_sqlite_i64(flush.elapsed_ms, "flush.elapsed_ms")?;
        let classifier_i64 = i64::from(flush.classifier_version);

        let inserted = tx
            .execute(
                "INSERT OR IGNORE INTO applied_flush
                 (flush_id, boot_id, topic_id, mode, elapsed_ms, ended_at_utc, utc_offset_seconds, classifier_version, slices_canonical, applied_at_utc)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    flush.flush_id,
                    flush.boot_id,
                    flush.topic_id,
                    flush.mode.as_db_str(),
                    elapsed_i64,
                    flush.ended_at_utc,
                    flush.utc_offset_seconds,
                    classifier_i64,
                    flush.slices_canonical,
                    now_utc,
                ],
            )
            .map_err(|e| format!("Failed to insert applied_flush: {e}"))?;

        if inserted == 0 {
            // Validate full payload + classifier_version + slices_canonical on duplicate flush_id.
            let existing: (String, i64, String, i64, String, i32, i64, String) = tx
                .query_row(
                    "SELECT boot_id, topic_id, mode, elapsed_ms, ended_at_utc, utc_offset_seconds, classifier_version, slices_canonical
                     FROM applied_flush WHERE flush_id = ?1",
                    params![flush.flush_id],
                    |row| {
                        Ok((
                            row.get(0)?,
                            row.get(1)?,
                            row.get(2)?,
                            row.get(3)?,
                            row.get(4)?,
                            row.get(5)?,
                            row.get(6)?,
                            row.get(7)?,
                        ))
                    },
                )
                .map_err(|e| format!("Failed to verify existing applied_flush: {e}"))?;

            let matches = existing.0 == flush.boot_id
                && existing.1 == flush.topic_id
                && existing.2 == flush.mode.as_db_str()
                && existing.3 == elapsed_i64
                && existing.4 == flush.ended_at_utc
                && existing.5 == flush.utc_offset_seconds
                && existing.6 == classifier_i64
                && existing.7 == flush.slices_canonical;

            if !matches {
                return Err(format!(
                    "Integrity error: flush_id '{}' reused with conflicting payload",
                    flush.flush_id
                ));
            }
            // Identical retry -> skip stat accumulation cleanly.
            continue;
        }

        // Apply pre-calculated immutable slices into `stat` with checked i64 accumulation
        // so SQLite never silently promotes an overflowing integer sum to REAL.
        for slice in &flush.slices {
            let slice_ms_i64 = to_sqlite_i64(slice.elapsed_ms, "slice.elapsed_ms")?;
            let (dq1, dq2, dq3, dq4, dbrk) = match slice.bucket {
                StatBucket::Q1 => (slice_ms_i64, 0, 0, 0, 0),
                StatBucket::Q2 => (0, slice_ms_i64, 0, 0, 0),
                StatBucket::Q3 => (0, 0, slice_ms_i64, 0, 0),
                StatBucket::Q4 => (0, 0, 0, slice_ms_i64, 0),
                StatBucket::Break => (0, 0, 0, 0, slice_ms_i64),
            };

            let existing_stat: Option<(i64, i64, i64, i64, i64)> = tx
                .query_row(
                    "SELECT focus_time_q1_ms, focus_time_q2_ms, focus_time_q3_ms, focus_time_q4_ms, break_time_ms
                     FROM stat WHERE date = ?1 AND topic_id = ?2",
                    params![slice.date, flush.topic_id],
                    |row| {
                        Ok((
                            row.get(0)?,
                            row.get(1)?,
                            row.get(2)?,
                            row.get(3)?,
                            row.get(4)?,
                        ))
                    },
                )
                .optional()
                .map_err(|e| format!("Failed to read existing stat row: {e}"))?;

            match existing_stat {
                Some((cur_q1, cur_q2, cur_q3, cur_q4, cur_brk)) => {
                    let new_q1 = cur_q1.checked_add(dq1).ok_or_else(|| {
                        format!(
                            "Integrity error: stat focus_time_q1_ms accumulation overflow for ({}, {})",
                            slice.date, flush.topic_id
                        )
                    })?;
                    let new_q2 = cur_q2.checked_add(dq2).ok_or_else(|| {
                        format!(
                            "Integrity error: stat focus_time_q2_ms accumulation overflow for ({}, {})",
                            slice.date, flush.topic_id
                        )
                    })?;
                    let new_q3 = cur_q3.checked_add(dq3).ok_or_else(|| {
                        format!(
                            "Integrity error: stat focus_time_q3_ms accumulation overflow for ({}, {})",
                            slice.date, flush.topic_id
                        )
                    })?;
                    let new_q4 = cur_q4.checked_add(dq4).ok_or_else(|| {
                        format!(
                            "Integrity error: stat focus_time_q4_ms accumulation overflow for ({}, {})",
                            slice.date, flush.topic_id
                        )
                    })?;
                    let new_brk = cur_brk.checked_add(dbrk).ok_or_else(|| {
                        format!(
                            "Integrity error: stat break_time_ms accumulation overflow for ({}, {})",
                            slice.date, flush.topic_id
                        )
                    })?;

                    tx.execute(
                        "UPDATE stat
                         SET focus_time_q1_ms = ?3,
                             focus_time_q2_ms = ?4,
                             focus_time_q3_ms = ?5,
                             focus_time_q4_ms = ?6,
                             break_time_ms = ?7
                         WHERE date = ?1 AND topic_id = ?2",
                        params![
                            slice.date,
                            flush.topic_id,
                            new_q1,
                            new_q2,
                            new_q3,
                            new_q4,
                            new_brk
                        ],
                    )
                    .map_err(|e| format!("Failed to update stat slice: {e}"))?;
                }
                None => {
                    tx.execute(
                        "INSERT INTO stat (date, topic_id, focus_time_q1_ms, focus_time_q2_ms, focus_time_q3_ms, focus_time_q4_ms, break_time_ms)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                        params![slice.date, flush.topic_id, dq1, dq2, dq3, dq4, dbrk],
                    )
                    .map_err(|e| format!("Failed to insert stat slice: {e}"))?;
                }
            }
        }
    }

    match validated_snapshot {
        Some((snap, remaining_i64, total_i64, current_cnt_i64, total_cnt_i64)) => {
            tx.execute(
                "INSERT INTO timer_snapshot
                 (id, schema_version, topic_id, mode, status, remaining_ms, total_ms, current_focus_count, total_focus_count, saved_at_utc)
                 VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(id) DO UPDATE SET
                   schema_version = excluded.schema_version,
                   topic_id = excluded.topic_id,
                   mode = excluded.mode,
                   status = excluded.status,
                   remaining_ms = excluded.remaining_ms,
                   total_ms = excluded.total_ms,
                   current_focus_count = excluded.current_focus_count,
                   total_focus_count = excluded.total_focus_count,
                   saved_at_utc = excluded.saved_at_utc",
                params![
                    TIMER_SNAPSHOT_SCHEMA_VERSION,
                    snap.topic_id,
                    snap.mode.as_db_str(),
                    snap.status.as_db_str(),
                    remaining_i64,
                    total_i64,
                    current_cnt_i64,
                    total_cnt_i64,
                    now_utc,
                ],
            )
            .map_err(|e| format!("Failed to upsert timer_snapshot: {e}"))?;
        }
        None => {
            tx.execute("DELETE FROM timer_snapshot WHERE id = 1", [])
                .map_err(|e| format!("Failed to clear timer_snapshot: {e}"))?;
        }
    }

    tx.commit()
        .map_err(|e| format!("Failed to commit SQLite checkpoint transaction: {e}"))?;
    Ok(())
}

fn handle_load_snapshot(conn: &Connection) -> Result<Option<PersistedTimerSnapshot>, String> {
    let row_opt: Option<(i64, i64, String, String, i64, i64, i64, i64)> = conn
        .query_row(
            "SELECT schema_version, topic_id, mode, status, remaining_ms, total_ms, current_focus_count, total_focus_count
             FROM timer_snapshot WHERE id = 1",
            [],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                    row.get(7)?,
                ))
            },
        )
        .optional()
        .map_err(|e| format!("Failed to read timer_snapshot: {e}"))?;

    let Some((schema_version, topic_id, mode_s, status_s, rem, tot, cur, total_cnt)) = row_opt
    else {
        return Ok(None);
    };

    if schema_version != TIMER_SNAPSHOT_SCHEMA_VERSION {
        return Err(format!(
            "Unsupported timer_snapshot schema_version {schema_version} (expected {TIMER_SNAPSHOT_SCHEMA_VERSION})"
        ));
    }

    // Fail-closed integrity check: referenced topic must exist.
    let topic_exists: Option<i64> = conn
        .query_row(
            "SELECT id FROM topic WHERE id = ?1",
            params![topic_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("Failed to verify snapshot topic: {e}"))?;

    if topic_exists.is_none() {
        return Err(format!(
            "Integrity error: timer_snapshot references missing topic_id {topic_id}"
        ));
    }

    // B2/T2: Reject invalid or out-of-range persisted values instead of silently normalizing corruption.
    let remaining_ms = from_sqlite_u64(rem, "timer_snapshot.remaining_ms")?;
    let total_ms = from_sqlite_u64_positive(tot, "timer_snapshot.total_ms")?;
    if remaining_ms > total_ms {
        return Err(format!(
            "Integrity error: timer_snapshot remaining_ms ({remaining_ms}) exceeds total_ms ({total_ms})"
        ));
    }
    let current_focus_count = from_sqlite_u32_min1(cur, "timer_snapshot.current_focus_count")?;
    let total_focus_count = from_sqlite_u32_min1(total_cnt, "timer_snapshot.total_focus_count")?;
    if current_focus_count > total_focus_count {
        return Err(format!(
            "Integrity error: timer_snapshot current_focus_count ({current_focus_count}) exceeds total_focus_count ({total_focus_count})"
        ));
    }

    Ok(Some(PersistedTimerSnapshot {
        topic_id,
        mode: TimerMode::from_db_str(&mode_s)?,
        status: TimerStatus::from_db_str(&status_s)?,
        remaining_ms,
        total_ms,
        current_focus_count,
        total_focus_count,
    }))
}

fn handle_load_topic_config(
    conn: &Connection,
    topic_id: i64,
) -> Result<Option<TopicTimerConfig>, String> {
    let row_opt: Option<(i64, String, i64, i64, i64, i64, i64)> = conn
        .query_row(
            "SELECT id, name, focus_time_ms, short_break_time_ms, long_break_time_ms, session_length, autostart_next_session
             FROM topic WHERE id = ?1",
            params![topic_id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                ))
            },
        )
        .optional()
        .map_err(|e| format!("Failed to load topic config {topic_id}: {e}"))?;

    let Some((id, name, focus_ms, short_ms, long_ms, session_len, autostart)) = row_opt else {
        return Ok(None);
    };

    Ok(Some(TopicTimerConfig {
        id,
        name,
        focus_time_ms: from_sqlite_u64_positive(focus_ms, "topic.focus_time_ms")?,
        short_break_time_ms: from_sqlite_u64_positive(short_ms, "topic.short_break_time_ms")?,
        long_break_time_ms: from_sqlite_u64_positive(long_ms, "topic.long_break_time_ms")?,
        session_length: from_sqlite_u32_min1(session_len, "topic.session_length")?,
        autostart_next_session: autostart != 0,
    }))
}

fn map_topic_row(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<(i64, String, String, String, i64, i64, i64, i64, i64, i64)> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
        row.get(8)?,
        row.get(9)?,
    ))
}

fn decode_topic_record(
    tuple: (i64, String, String, String, i64, i64, i64, i64, i64, i64),
) -> Result<TopicRecord, String> {
    let (id, name, color_hex, shape, focus_ms, short_ms, long_ms, session_len, autostart, dnd) =
        tuple;
    Ok(TopicRecord {
        id,
        name,
        color_hex,
        shape,
        focus_time_ms: from_sqlite_u64_positive(focus_ms, "topic.focus_time_ms")?,
        short_break_time_ms: from_sqlite_u64_positive(short_ms, "topic.short_break_time_ms")?,
        long_break_time_ms: from_sqlite_u64_positive(long_ms, "topic.long_break_time_ms")?,
        session_length: from_sqlite_u32_min1(session_len, "topic.session_length")?,
        autostart_next_session: autostart != 0,
        dnd_enabled: dnd != 0,
    })
}

fn handle_list_topics(conn: &Connection) -> Result<Vec<TopicRecord>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, name, color_hex, shape, focus_time_ms, short_break_time_ms, long_break_time_ms, session_length, autostart_next_session, dnd_enabled
             FROM topic ORDER BY id ASC",
        )
        .map_err(|e| format!("Failed to prepare list_topics query: {e}"))?;

    let rows = stmt
        .query_map([], map_topic_row)
        .map_err(|e| format!("Failed to execute list_topics query: {e}"))?;

    let mut topics = Vec::new();
    for row_res in rows {
        let tuple = row_res.map_err(|e| format!("Failed to read topic row: {e}"))?;
        topics.push(decode_topic_record(tuple)?);
    }
    Ok(topics)
}

fn handle_get_topic(conn: &Connection, topic_id: i64) -> Result<Option<TopicRecord>, String> {
    let row_opt = conn
        .query_row(
            "SELECT id, name, color_hex, shape, focus_time_ms, short_break_time_ms, long_break_time_ms, session_length, autostart_next_session, dnd_enabled
             FROM topic WHERE id = ?1",
            params![topic_id],
            map_topic_row,
        )
        .optional()
        .map_err(|e| format!("Failed to load topic {topic_id}: {e}"))?;

    match row_opt {
        Some(tuple) => Ok(Some(decode_topic_record(tuple)?)),
        None => Ok(None),
    }
}

fn handle_create_topic_record(
    conn: &mut Connection,
    input: &TopicUpsertInput,
) -> Result<TopicRecord, String> {
    let validated = input.validate()?;
    let focus_i64 = to_sqlite_i64(validated.focus_time_ms, "topic.focus_time_ms")?;
    let short_i64 = to_sqlite_i64(validated.short_break_time_ms, "topic.short_break_time_ms")?;
    let long_i64 = to_sqlite_i64(validated.long_break_time_ms, "topic.long_break_time_ms")?;
    let session_i64 = i64::from(validated.session_length);
    let autostart_i64 = i64::from(validated.autostart_next_session);
    let dnd_i64 = i64::from(validated.dnd_enabled);

    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| format!("Failed to begin create_topic transaction: {e}"))?;

    tx.execute(
        "INSERT INTO topic (name, color_hex, shape, focus_time_ms, short_break_time_ms, long_break_time_ms, session_length, autostart_next_session, dnd_enabled)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            validated.name,
            validated.color_hex,
            validated.shape,
            focus_i64,
            short_i64,
            long_i64,
            session_i64,
            autostart_i64,
            dnd_i64
        ],
    )
    .map_err(|e| format!("Failed to create topic '{}': {e}", validated.name))?;

    let id = tx.last_insert_rowid();
    tx.commit()
        .map_err(|e| format!("Failed to commit create_topic transaction: {e}"))?;

    handle_get_topic(conn, id)?
        .ok_or_else(|| format!("Integrity error: newly created topic {id} could not be read back"))
}

fn handle_update_topic_record(
    conn: &mut Connection,
    topic_id: i64,
    input: &TopicUpsertInput,
) -> Result<TopicRecord, String> {
    let validated = input.validate()?;
    let focus_i64 = to_sqlite_i64(validated.focus_time_ms, "topic.focus_time_ms")?;
    let short_i64 = to_sqlite_i64(validated.short_break_time_ms, "topic.short_break_time_ms")?;
    let long_i64 = to_sqlite_i64(validated.long_break_time_ms, "topic.long_break_time_ms")?;
    let session_i64 = i64::from(validated.session_length);
    let autostart_i64 = i64::from(validated.autostart_next_session);
    let dnd_i64 = i64::from(validated.dnd_enabled);

    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| format!("Failed to begin update_topic transaction: {e}"))?;

    let updated_rows = tx
        .execute(
            "UPDATE topic
             SET name = ?2,
                 color_hex = ?3,
                 shape = ?4,
                 focus_time_ms = ?5,
                 short_break_time_ms = ?6,
                 long_break_time_ms = ?7,
                 session_length = ?8,
                 autostart_next_session = ?9,
                 dnd_enabled = ?10
             WHERE id = ?1",
            params![
                topic_id,
                validated.name,
                validated.color_hex,
                validated.shape,
                focus_i64,
                short_i64,
                long_i64,
                session_i64,
                autostart_i64,
                dnd_i64
            ],
        )
        .map_err(|e| format!("Failed to update topic {topic_id}: {e}"))?;

    if updated_rows == 0 {
        return Err(format!("Topic {topic_id} does not exist"));
    }

    tx.commit()
        .map_err(|e| format!("Failed to commit update_topic transaction: {e}"))?;

    handle_get_topic(conn, topic_id)?
        .ok_or_else(|| format!("Integrity error: updated topic {topic_id} could not be read back"))
}

fn handle_get_preference(conn: &Connection, key: &str) -> Result<Option<String>, String> {
    conn.query_row(
        "SELECT value FROM preferences WHERE key = ?1",
        params![key],
        |row| row.get(0),
    )
    .optional()
    .map_err(|e| format!("Failed to read preference '{key}': {e}"))
}

fn handle_get_all_preferences(conn: &Connection) -> Result<BTreeMap<String, String>, String> {
    let mut stmt = conn
        .prepare("SELECT key, value FROM preferences ORDER BY key ASC")
        .map_err(|e| format!("Failed to prepare get_all_preferences query: {e}"))?;
    let rows = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|e| format!("Failed to execute get_all_preferences query: {e}"))?;

    let mut map = BTreeMap::new();
    for row_res in rows {
        let (k, v) = row_res.map_err(|e| format!("Failed to read preference row: {e}"))?;
        map.insert(k, v);
    }
    Ok(map)
}

fn handle_set_preference(conn: &mut Connection, key: &str, value: &str) -> Result<(), String> {
    if key.trim().is_empty() {
        return Err("Preference key cannot be empty".to_string());
    }
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| format!("Failed to begin set_preference transaction: {e}"))?;
    tx.execute(
        "INSERT INTO preferences (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )
    .map_err(|e| format!("Failed to upsert preference '{key}': {e}"))?;
    tx.commit()
        .map_err(|e| format!("Failed to commit set_preference transaction: {e}"))?;
    Ok(())
}

fn handle_create_topic(conn: &Connection, name: &str) -> Result<i64, String> {
    conn.execute("INSERT INTO topic (name) VALUES (?1)", params![name])
        .map_err(|e| format!("Failed to create topic '{name}': {e}"))?;
    Ok(conn.last_insert_rowid())
}

fn handle_create_topic_with_config(
    conn: &Connection,
    config: &TopicTimerConfig,
) -> Result<i64, String> {
    let focus_i64 = to_sqlite_i64(config.focus_time_ms, "topic.focus_time_ms")?;
    let short_i64 = to_sqlite_i64(config.short_break_time_ms, "topic.short_break_time_ms")?;
    let long_i64 = to_sqlite_i64(config.long_break_time_ms, "topic.long_break_time_ms")?;
    let session_i64 = i64::from(config.safe_session_length());
    let autostart_i64 = i64::from(config.autostart_next_session);

    conn.execute(
        "INSERT INTO topic (name, focus_time_ms, short_break_time_ms, long_break_time_ms, session_length, autostart_next_session)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            config.name,
            focus_i64,
            short_i64,
            long_i64,
            session_i64,
            autostart_i64
        ],
    )
    .map_err(|e| format!("Failed to create topic '{}': {e}", config.name))?;
    Ok(conn.last_insert_rowid())
}

fn handle_delete_topic(conn: &mut Connection, topic_id: i64) -> Result<(), String> {
    if topic_id == 1 {
        return Err("Default topic (id=1) cannot be deleted".to_string());
    }

    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| format!("Failed to begin delete_topic transaction: {e}"))?;

    let referenced_by_snapshot: Option<i64> = tx
        .query_row(
            "SELECT topic_id FROM timer_snapshot WHERE id = 1 AND topic_id = ?1",
            params![topic_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| {
            format!("Failed to check timer_snapshot reference for topic {topic_id}: {e}")
        })?;

    if referenced_by_snapshot.is_some() {
        return Err(format!(
            "Topic {topic_id} cannot be deleted because it is referenced by an active timer snapshot"
        ));
    }

    let deleted = tx
        .execute("DELETE FROM topic WHERE id = ?1", params![topic_id])
        .map_err(|e| format!("Failed to delete topic {topic_id}: {e}"))?;

    if deleted == 0 {
        return Err(format!("Topic {topic_id} does not exist"));
    }

    tx.commit()
        .map_err(|e| format!("Failed to commit delete_topic transaction: {e}"))?;
    Ok(())
}

fn handle_get_stats_range(
    conn: &Connection,
    start_date: &str,
    end_date: &str,
    topic_id: Option<i64>,
) -> Result<StatsRangeResult, String> {
    let raw_rows: Vec<(String, i64, i64, i64, i64, i64)> = match topic_id {
        Some(tid) => {
            let mut stmt = conn
                .prepare(
                    "SELECT date, focus_time_q1_ms, focus_time_q2_ms, focus_time_q3_ms, focus_time_q4_ms, break_time_ms
                     FROM stat
                     WHERE date >= ?1 AND date <= ?2 AND topic_id = ?3
                     ORDER BY date ASC",
                )
                .map_err(|e| format!("Failed to prepare filtered stats query: {e}"))?;
            let mapped = stmt
                .query_map(params![start_date, end_date, tid], |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                    ))
                })
                .map_err(|e| format!("Failed to execute filtered stats query: {e}"))?;
            let mut out = Vec::new();
            for r in mapped {
                out.push(r.map_err(|e| format!("Failed to read stat row: {e}"))?);
            }
            out
        }
        None => {
            let mut stmt = conn
                .prepare(
                    "SELECT date, focus_time_q1_ms, focus_time_q2_ms, focus_time_q3_ms, focus_time_q4_ms, break_time_ms
                     FROM stat
                     WHERE date >= ?1 AND date <= ?2
                     ORDER BY date ASC, topic_id ASC",
                )
                .map_err(|e| format!("Failed to prepare unfiltered stats query: {e}"))?;
            let mapped = stmt
                .query_map(params![start_date, end_date], |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                    ))
                })
                .map_err(|e| format!("Failed to execute unfiltered stats query: {e}"))?;
            let mut out = Vec::new();
            for r in mapped {
                out.push(r.map_err(|e| format!("Failed to read stat row: {e}"))?);
            }
            out
        }
    };

    // Aggregate per date with strict checked_add across all buckets and topics.
    let mut by_date: BTreeMap<String, (u64, u64, u64, u64, u64)> = BTreeMap::new();
    for (date, q1_raw, q2_raw, q3_raw, q4_raw, brk_raw) in raw_rows {
        let q1 = from_sqlite_u64(q1_raw, "stat.focus_time_q1_ms")?;
        let q2 = from_sqlite_u64(q2_raw, "stat.focus_time_q2_ms")?;
        let q3 = from_sqlite_u64(q3_raw, "stat.focus_time_q3_ms")?;
        let q4 = from_sqlite_u64(q4_raw, "stat.focus_time_q4_ms")?;
        let brk = from_sqlite_u64(brk_raw, "stat.break_time_ms")?;

        let entry = by_date.entry(date.clone()).or_insert((0, 0, 0, 0, 0));
        entry.0 = entry
            .0
            .checked_add(q1)
            .ok_or_else(|| format!("Integrity error: daily q1 overflow on {date}"))?;
        entry.1 = entry
            .1
            .checked_add(q2)
            .ok_or_else(|| format!("Integrity error: daily q2 overflow on {date}"))?;
        entry.2 = entry
            .2
            .checked_add(q3)
            .ok_or_else(|| format!("Integrity error: daily q3 overflow on {date}"))?;
        entry.3 = entry
            .3
            .checked_add(q4)
            .ok_or_else(|| format!("Integrity error: daily q4 overflow on {date}"))?;
        entry.4 = entry
            .4
            .checked_add(brk)
            .ok_or_else(|| format!("Integrity error: daily break overflow on {date}"))?;
    }

    let mut daily = Vec::with_capacity(by_date.len());
    let mut sum_q1: u64 = 0;
    let mut sum_q2: u64 = 0;
    let mut sum_q3: u64 = 0;
    let mut sum_q4: u64 = 0;
    let mut sum_focus: u64 = 0;
    let mut sum_break: u64 = 0;
    let mut active_days_usize: usize = 0;

    for (date, (q1, q2, q3, q4, brk)) in by_date {
        let day_focus = q1
            .checked_add(q2)
            .and_then(|v| v.checked_add(q3))
            .and_then(|v| v.checked_add(q4))
            .ok_or_else(|| format!("Integrity error: daily total_focus overflow on {date}"))?;
        let day_activity = day_focus
            .checked_add(brk)
            .ok_or_else(|| format!("Integrity error: daily total_activity overflow on {date}"))?;

        if day_activity > 0 {
            active_days_usize = active_days_usize
                .checked_add(1)
                .ok_or_else(|| "Integrity error: active_days count overflow".to_string())?;
        }

        sum_q1 = sum_q1
            .checked_add(q1)
            .ok_or_else(|| "Integrity error: summary q1 overflow".to_string())?;
        sum_q2 = sum_q2
            .checked_add(q2)
            .ok_or_else(|| "Integrity error: summary q2 overflow".to_string())?;
        sum_q3 = sum_q3
            .checked_add(q3)
            .ok_or_else(|| "Integrity error: summary q3 overflow".to_string())?;
        sum_q4 = sum_q4
            .checked_add(q4)
            .ok_or_else(|| "Integrity error: summary q4 overflow".to_string())?;
        sum_focus = sum_focus
            .checked_add(day_focus)
            .ok_or_else(|| "Integrity error: summary total_focus overflow".to_string())?;
        sum_break = sum_break
            .checked_add(brk)
            .ok_or_else(|| "Integrity error: summary break overflow".to_string())?;

        daily.push(DailyStatAggregate {
            date,
            focus_time_q1_ms: q1,
            focus_time_q2_ms: q2,
            focus_time_q3_ms: q3,
            focus_time_q4_ms: q4,
            total_focus_time_ms: day_focus,
            break_time_ms: brk,
        });
    }

    // Also validate total_focus + total_break does not overflow u64.
    let _ = sum_focus
        .checked_add(sum_break)
        .ok_or_else(|| "Integrity error: summary focus+break overflow".to_string())?;

    let active_days = u32::try_from(active_days_usize)
        .map_err(|_| "Integrity error: active_days exceeds u32::MAX".to_string())?;

    Ok(StatsRangeResult {
        summary: StatsSummary {
            start_date: start_date.to_string(),
            end_date: end_date.to_string(),
            topic_id,
            focus_time_q1_ms: sum_q1,
            focus_time_q2_ms: sum_q2,
            focus_time_q3_ms: sum_q3,
            focus_time_q4_ms: sum_q4,
            total_focus_time_ms: sum_focus,
            break_time_ms: sum_break,
            active_days,
        },
        daily,
    })
}

fn handle_get_widget_settings(conn: &Connection) -> Result<WidgetSettingsRecord, String> {
    let row_opt: Option<(
        Option<i64>,
        Option<i64>,
        Option<String>,
        i64,
        i64,
        String,
        String,
        i64,
        i64,
        String,
        i64,
    )> = conn
        .query_row(
            "SELECT x, y, monitor_id, width, height, size_preset, position_preset, always_on_top, click_through, mode, visible
             FROM widget_settings WHERE id = 1",
            [],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                    row.get(7)?,
                    row.get(8)?,
                    row.get(9)?,
                    row.get(10)?,
                ))
            },
        )
        .optional()
        .map_err(|e| format!("Failed to read widget_settings: {e}"))?;

    let Some((
        x,
        y,
        monitor_id,
        width,
        height,
        size_preset,
        position_preset,
        always_on_top,
        click_through,
        mode,
        visible,
    )) = row_opt
    else {
        return Ok(WidgetSettingsRecord::default());
    };

    let x_i32 =
        match x {
            Some(v) => Some(i32::try_from(v).map_err(|_| {
                format!("Integrity error: widget_settings.x ({v}) out of i32 range")
            })?),
            None => None,
        };
    let y_i32 =
        match y {
            Some(v) => Some(i32::try_from(v).map_err(|_| {
                format!("Integrity error: widget_settings.y ({v}) out of i32 range")
            })?),
            None => None,
        };

    WidgetSettingsRecord {
        x: x_i32,
        y: y_i32,
        monitor_id,
        width: from_sqlite_u32_min1(width, "widget_settings.width")?,
        height: from_sqlite_u32_min1(height, "widget_settings.height")?,
        size_preset,
        position_preset,
        always_on_top: always_on_top != 0,
        click_through: click_through != 0,
        mode,
        visible: visible != 0,
    }
    .validate()
}

fn handle_save_widget_settings(
    conn: &mut Connection,
    settings: &WidgetSettingsRecord,
) -> Result<WidgetSettingsRecord, String> {
    let validated = settings.validate()?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| format!("Failed to begin save_widget_settings transaction: {e}"))?;

    tx.execute(
        "INSERT INTO widget_settings
         (id, x, y, monitor_id, width, height, size_preset, position_preset, always_on_top, click_through, mode, visible)
         VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT(id) DO UPDATE SET
           x = excluded.x,
           y = excluded.y,
           monitor_id = excluded.monitor_id,
           width = excluded.width,
           height = excluded.height,
           size_preset = excluded.size_preset,
           position_preset = excluded.position_preset,
           always_on_top = excluded.always_on_top,
           click_through = excluded.click_through,
           mode = excluded.mode,
           visible = excluded.visible",
        params![
            validated.x.map(i64::from),
            validated.y.map(i64::from),
            validated.monitor_id,
            i64::from(validated.width),
            i64::from(validated.height),
            validated.size_preset,
            validated.position_preset,
            i64::from(validated.always_on_top),
            i64::from(validated.click_through),
            validated.mode,
            i64::from(validated.visible),
        ],
    )
    .map_err(|e| format!("Failed to upsert widget_settings: {e}"))?;

    tx.commit()
        .map_err(|e| format!("Failed to commit save_widget_settings transaction: {e}"))?;

    Ok(validated)
}

fn handle_get_stat(
    conn: &Connection,
    date: &str,
    topic_id: i64,
) -> Result<Option<DailyStatRow>, String> {
    let row_opt: Option<(String, i64, i64, i64, i64, i64, i64)> = conn
        .query_row(
            "SELECT date, topic_id, focus_time_q1_ms, focus_time_q2_ms, focus_time_q3_ms, focus_time_q4_ms, break_time_ms
             FROM stat WHERE date = ?1 AND topic_id = ?2",
            params![date, topic_id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                ))
            },
        )
        .optional()
        .map_err(|e| format!("Failed to query stat: {e}"))?;

    let Some((date, topic_id, q1, q2, q3, q4, brk)) = row_opt else {
        return Ok(None);
    };

    Ok(Some(DailyStatRow {
        date,
        topic_id,
        focus_time_q1_ms: from_sqlite_u64(q1, "stat.focus_time_q1_ms")?,
        focus_time_q2_ms: from_sqlite_u64(q2, "stat.focus_time_q2_ms")?,
        focus_time_q3_ms: from_sqlite_u64(q3, "stat.focus_time_q3_ms")?,
        focus_time_q4_ms: from_sqlite_u64(q4, "stat.focus_time_q4_ms")?,
        break_time_ms: from_sqlite_u64(brk, "stat.break_time_ms")?,
    }))
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    use chrono::{DateTime, Utc};

    use super::*;
    use crate::engine::types::{RecoveryOutcome, TopicTimerConfig};
    use crate::engine::PomodoroEngineHandle;

    fn make_temp_db_path(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("tomato_s3_2_{label}_{nanos}.db"))
    }

    fn cleanup_db(path: &PathBuf) {
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(format!("{}-wal", path.display()));
        let _ = std::fs::remove_file(format!("{}-shm", path.display()));
    }

    fn fixed_utc(rfc3339: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(rfc3339)
            .unwrap()
            .with_timezone(&Utc)
    }

    #[tokio::test]
    async fn idempotent_retry_applies_identical_flush_only_once() {
        let db = SqliteEnginePersistence::open_in_memory().unwrap();
        let flush = ElapsedFlush::new(
            "boot1-1".to_string(),
            "boot1".to_string(),
            1,
            TimerMode::Focus,
            60_000,
            fixed_utc("2026-12-04T15:00:00Z"),
            -10_800, // 12:00 BRT -> ends at 12:00, so [11:59, 12:00) is Q1
        );

        db.commit_checkpoint(vec![flush.clone()], None)
            .await
            .unwrap();
        db.commit_checkpoint(vec![flush.clone()], None)
            .await
            .unwrap();

        let stat = db.get_stat("2026-12-04", 1).await.unwrap().unwrap();
        assert_eq!(stat.focus_time_q1_ms, 60_000);
        assert_eq!(db.count_applied_flushes().await.unwrap(), 1);
    }

    #[tokio::test]
    async fn conflicting_payload_on_same_flush_id_fails_and_rolls_back_all_fields() {
        let db = SqliteEnginePersistence::open_in_memory().unwrap();
        let base = ElapsedFlush::new(
            "boot1-1".to_string(),
            "boot1".to_string(),
            1,
            TimerMode::Focus,
            60_000,
            fixed_utc("2026-12-04T14:00:00Z"),
            -10_800,
        );
        db.commit_checkpoint(vec![base.clone()], None)
            .await
            .unwrap();

        // Isolated mutation of every validated field (all 8 fields including classifier_version & slices_canonical)
        // Each variant is internally self-consistent so it reaches SQLite duplicate-flush_id verification.
        let mut diff_boot = base.clone();
        diff_boot.boot_id = "boot2".to_string();
        assert!(db.commit_checkpoint(vec![diff_boot], None).await.is_err());

        let other_topic = db.create_topic("Other").await.unwrap();
        let mut diff_topic = base.clone();
        diff_topic.topic_id = other_topic;
        assert!(db.commit_checkpoint(vec![diff_topic], None).await.is_err());

        let diff_mode = ElapsedFlush::new(
            base.flush_id.clone(),
            base.boot_id.clone(),
            base.topic_id,
            TimerMode::ShortBreak,
            base.elapsed_ms,
            fixed_utc("2026-12-04T14:00:00Z"),
            -10_800,
        );
        assert!(db.commit_checkpoint(vec![diff_mode], None).await.is_err());

        let diff_elapsed = ElapsedFlush::new(
            base.flush_id.clone(),
            base.boot_id.clone(),
            base.topic_id,
            base.mode,
            30_000,
            fixed_utc("2026-12-04T14:00:00Z"),
            -10_800,
        );
        assert!(db
            .commit_checkpoint(vec![diff_elapsed], None)
            .await
            .is_err());

        let mut diff_ended = base.clone();
        diff_ended.ended_at_utc = "2026-12-04T14:01:00.000Z".to_string();
        assert!(db.commit_checkpoint(vec![diff_ended], None).await.is_err());

        let mut diff_offset = base.clone();
        diff_offset.utc_offset_seconds = 0;
        assert!(db.commit_checkpoint(vec![diff_offset], None).await.is_err());

        let mut diff_classifier = base.clone();
        diff_classifier.classifier_version = 2;
        assert!(db
            .commit_checkpoint(vec![diff_classifier], None)
            .await
            .is_err());

        let mut diff_slices = base.clone();
        diff_slices.slices[0].bucket = StatBucket::Q2;
        diff_slices.slices_canonical = "2026-12-04:q2:60000".to_string();
        assert!(db.commit_checkpoint(vec![diff_slices], None).await.is_err());

        // Stat remained untouched (60_000ms)
        let stat = db.get_stat("2026-12-04", 1).await.unwrap().unwrap();
        assert_eq!(stat.focus_time_q1_ms, 60_000);
    }

    #[tokio::test]
    async fn flush_crossing_midnight_and_quarter_boundaries_splits_exactly() {
        let db = SqliteEnginePersistence::open_in_memory().unwrap();

        // 1. Crossing midnight: 2026-12-04 23:59:30 -> 2026-12-05 00:00:30 UTC (offset 0)
        let midnight_flush = ElapsedFlush::new(
            "boot1-mid".to_string(),
            "boot1".to_string(),
            1,
            TimerMode::Focus,
            60_000,
            fixed_utc("2026-12-05T00:00:30Z"),
            0,
        );
        assert_eq!(
            midnight_flush.slices_canonical,
            "2026-12-04:q3:30000;2026-12-05:q4:30000"
        );
        db.commit_checkpoint(vec![midnight_flush], None)
            .await
            .unwrap();

        let day1 = db.get_stat("2026-12-04", 1).await.unwrap().unwrap();
        let day2 = db.get_stat("2026-12-05", 1).await.unwrap().unwrap();
        assert_eq!(day1.focus_time_q3_ms, 30_000);
        assert_eq!(day2.focus_time_q4_ms, 30_000);

        // 2. Crossing quarter boundary: 11:59:30 -> 12:00:30 UTC (Q1 -> Q2)
        let quarter_flush = ElapsedFlush::new(
            "boot1-qtr".to_string(),
            "boot1".to_string(),
            1,
            TimerMode::Focus,
            60_000,
            fixed_utc("2026-12-06T12:00:30Z"),
            0,
        );
        assert_eq!(
            quarter_flush.slices_canonical,
            "2026-12-06:q1:30000;2026-12-06:q2:30000"
        );
        db.commit_checkpoint(vec![quarter_flush], None)
            .await
            .unwrap();

        let day3 = db.get_stat("2026-12-06", 1).await.unwrap().unwrap();
        assert_eq!(day3.focus_time_q1_ms, 30_000);
        assert_eq!(day3.focus_time_q2_ms, 30_000);
    }

    #[tokio::test]
    async fn post_commit_lost_confirmation_and_actor_retry_does_not_double_count() {
        struct DropFirstAckWrapper {
            inner: SqliteEnginePersistence,
            drop_next_ack: AtomicBool,
        }

        impl EnginePersistence for DropFirstAckWrapper {
            fn commit_checkpoint(
                &self,
                flushes: Vec<ElapsedFlush>,
                snapshot: Option<PersistedTimerSnapshot>,
            ) -> PersistenceFuture<'_, ()> {
                let inner = self.inner.clone();
                let should_drop = self.drop_next_ack.swap(false, Ordering::SeqCst);
                Box::pin(async move {
                    // Commit succeeds in SQLite FIRST...
                    inner.commit_checkpoint(flushes, snapshot).await?;
                    // ...then simulate lost oneshot/timeout before actor gets confirmation!
                    if should_drop {
                        return Err("simulated lost oneshot after commit".to_string());
                    }
                    Ok(())
                })
            }

            fn load_snapshot(&self) -> PersistenceFuture<'_, Option<PersistedTimerSnapshot>> {
                self.inner.load_snapshot()
            }

            fn load_topic_config(
                &self,
                topic_id: i64,
            ) -> PersistenceFuture<'_, Option<TopicTimerConfig>> {
                self.inner.load_topic_config(topic_id)
            }
        }

        let sqlite = SqliteEnginePersistence::open_in_memory().unwrap();
        let wrapper = Arc::new(DropFirstAckWrapper {
            inner: sqlite.clone(),
            drop_next_ack: AtomicBool::new(false),
        });

        let (handle, _) = PomodoroEngineHandle::spawn_with_retry_backoff(
            TopicTimerConfig::default(),
            wrapper.clone(),
            Duration::from_millis(25),
            |_| {},
        )
        .await;

        handle.toggle().await.unwrap();
        tokio::time::sleep(Duration::from_millis(45)).await;

        // Drop ack AFTER SQLite commits the pause delta!
        wrapper.drop_next_ack.store(true, Ordering::SeqCst);
        let paused = handle.toggle().await.unwrap();
        assert!(paused.last_persistence_error.is_some());
        assert_eq!(sqlite.count_applied_flushes().await.unwrap(), 1);

        // Wait for actor backoff retry -> retries same flush_id -> idempotent!
        tokio::time::sleep(Duration::from_millis(75)).await;
        let recovered = handle.get_state().await.unwrap();
        assert!(recovered.last_persistence_error.is_none());
        assert_eq!(sqlite.count_applied_flushes().await.unwrap(), 1);
    }

    #[tokio::test]
    async fn default_topic_protection_cascade_delete_and_missing_preference() {
        let db = SqliteEnginePersistence::open_in_memory().unwrap();

        // Missing preference returns Ok(None)
        assert_eq!(db.get_preference("nonexistent").await.unwrap(), None);

        // Domain blocks Default topic deletion
        assert!(db.delete_topic(1).await.is_err());

        // Direct SQLite trigger also blocks Default topic deletion
        let mut raw = Connection::open_in_memory().unwrap();
        initialize_and_migrate(&mut raw, false).unwrap();
        assert!(raw.execute("DELETE FROM topic WHERE id = 1", []).is_err());

        // Custom topic ON DELETE CASCADE removes its stats
        let topic_id = db.create_topic("Coding").await.unwrap();
        let flush = ElapsedFlush::new(
            "boot1-c".to_string(),
            "boot1".to_string(),
            topic_id,
            TimerMode::Focus,
            30_000,
            fixed_utc("2026-12-04T10:00:00Z"),
            0,
        );
        db.commit_checkpoint(vec![flush], None).await.unwrap();
        assert!(db.get_stat("2026-12-04", topic_id).await.unwrap().is_some());

        db.delete_topic(topic_id).await.unwrap();
        assert!(db.get_stat("2026-12-04", topic_id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn future_schema_version_rejected_without_enabling_wal_and_reopen_preserves_state() {
        // 1. Future schema version rejected BEFORE enabling WAL
        let future_path = make_temp_db_path("future_schema");
        {
            let conn = Connection::open(&future_path).unwrap();
            conn.execute_batch(
                "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL);
                 INSERT INTO schema_migrations (version, applied_at) VALUES (99, '2026-12-04T00:00:00Z');",
            )
            .unwrap();
        }
        let open_err = SqliteEnginePersistence::open_file(future_path.clone());
        assert!(open_err.is_err());
        // Verify WAL was NOT enabled on the rejected future DB
        {
            let conn = Connection::open(&future_path).unwrap();
            let mode: String = conn
                .pragma_query_value(None, "journal_mode", |r| r.get(0))
                .unwrap();
            assert!(!mode.eq_ignore_ascii_case("wal"));
        }
        cleanup_db(&future_path);

        // 2. File DB reopen preserves applied_flush and recovers Running -> Paused without advancing
        let file_path = make_temp_db_path("reopen");
        {
            let db1 = SqliteEnginePersistence::open_file(file_path.clone()).unwrap();
            let snap = PersistedTimerSnapshot {
                topic_id: 1,
                mode: TimerMode::Focus,
                status: TimerStatus::Running,
                remaining_ms: 1_200_000,
                total_ms: 1_500_000,
                current_focus_count: 2,
                total_focus_count: 4,
            };
            let flush = ElapsedFlush::new(
                "boot-file-1".to_string(),
                "boot-file".to_string(),
                1,
                TimerMode::Focus,
                60_000,
                fixed_utc("2026-12-04T10:00:00Z"),
                0,
            );
            db1.commit_checkpoint(vec![flush], Some(snap))
                .await
                .unwrap();
        }
        {
            let db2 = Arc::new(SqliteEnginePersistence::open_file(file_path.clone()).unwrap());
            assert_eq!(db2.count_applied_flushes().await.unwrap(), 1);

            let (handle, outcome) =
                PomodoroEngineHandle::spawn(TopicTimerConfig::default(), db2, |_| {}).await;
            assert!(matches!(outcome, RecoveryOutcome::Recovered(_)));
            let state = handle.get_state().await.unwrap();
            assert_eq!(state.status, TimerStatus::Paused);
            assert_eq!(state.remaining_ms, 1_200_000);
            assert_eq!(state.current_focus_count, 2);
        }
        cleanup_db(&file_path);
    }

    #[tokio::test]
    async fn worker_shutdown_and_operational_timeout_return_distinct_errors_without_deadlock() {
        // 1. Operational timeout
        let db_timeout = SqliteEnginePersistence::open_with_timeout(
            SqliteTarget::InMemory,
            Duration::from_millis(30),
        )
        .unwrap();
        let slow_res = SqliteEnginePersistence::execute(
            db_timeout.tx.clone(),
            db_timeout.op_timeout,
            |reply| DbCommand::SimulateSlowOp {
                delay: Duration::from_millis(120),
                reply,
            },
        )
        .await;
        assert_eq!(
            slow_res.unwrap_err(),
            "SQLite persistence operation timed out"
        );

        // 2. Worker unexpected termination
        let db_closed = SqliteEnginePersistence::open_in_memory().unwrap();
        let (done_tx, done_rx) = oneshot::channel();
        db_closed
            .tx
            .send(DbCommand::ForceShutdown { reply: done_tx })
            .await
            .unwrap();
        let _ = done_rx.await;
        tokio::time::sleep(Duration::from_millis(20)).await;

        let err = db_closed.load_snapshot().await.unwrap_err();
        assert_eq!(err, "SQLite persistence worker terminated unexpectedly");
    }

    #[test]
    fn interrupted_migration_rolls_back_and_reexecutes_cleanly() {
        // T1: Inject a real failure during migration v1 AFTER all v1 DDL runs
        // and BEFORE recording version 1 in schema_migrations.
        let mut conn = Connection::open_in_memory().unwrap();
        let err = migrations::initialize_and_migrate_with_fault(&mut conn, false, true);
        assert!(err.is_err());

        // Verify NO partial v1 tables or triggers remained after rollback
        let remaining_objects: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master
                 WHERE name IN ('schema_migrations', 'topic', 'stat', 'preferences', 'timer_snapshot', 'applied_flush', 'widget_settings', 'prevent_delete_default_topic')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(remaining_objects, 0);
        assert_eq!(migrations::read_schema_version(&conn).unwrap(), 0);

        // Re-run official migration cleanly and verify full schema + idempotency
        initialize_and_migrate(&mut conn, false).unwrap();
        assert_eq!(
            migrations::read_schema_version(&conn).unwrap(),
            migrations::CURRENT_SCHEMA_VERSION
        );
        let default_topic: String = conn
            .query_row("SELECT name FROM topic WHERE id = 1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(default_topic, "Default");
        initialize_and_migrate(&mut conn, false).unwrap();
    }

    #[tokio::test]
    async fn b1_inconsistent_slices_and_canonical_rejected_without_mutating_db() {
        let db = SqliteEnginePersistence::open_in_memory().unwrap();
        let mut bad_flush = ElapsedFlush::new(
            "boot1-bad".to_string(),
            "boot1".to_string(),
            1,
            TimerMode::Focus,
            60_000,
            fixed_utc("2026-12-04T15:00:00Z"),
            -10_800,
        );
        // Mutate slices while leaving slices_canonical untouched (B1 required test)
        bad_flush.slices[0].elapsed_ms = 30_000;

        let snap = PersistedTimerSnapshot {
            topic_id: 1,
            mode: TimerMode::Focus,
            status: TimerStatus::Paused,
            remaining_ms: 1_000_000,
            total_ms: 1_500_000,
            current_focus_count: 1,
            total_focus_count: 4,
        };

        assert!(db
            .commit_checkpoint(vec![bad_flush], Some(snap.clone()))
            .await
            .is_err());

        // Confirm zero writes occurred to applied_flush, stat, or timer_snapshot
        assert_eq!(db.count_applied_flushes().await.unwrap(), 0);
        assert!(db.get_stat("2026-12-04", 1).await.unwrap().is_none());
        assert!(db.load_snapshot().await.unwrap().is_none());

        // Also reject incoherent bucket vs mode (Break bucket on Focus mode)
        let mut wrong_bucket = ElapsedFlush::new(
            "boot1-bad2".to_string(),
            "boot1".to_string(),
            1,
            TimerMode::Focus,
            60_000,
            fixed_utc("2026-12-04T15:00:00Z"),
            -10_800,
        );
        wrong_bucket.slices[0].bucket = StatBucket::Break;
        wrong_bucket.slices_canonical = "2026-12-04:break:60000".to_string();
        assert!(db
            .commit_checkpoint(vec![wrong_bucket], Some(snap))
            .await
            .is_err());
        assert_eq!(db.count_applied_flushes().await.unwrap(), 0);
    }

    #[tokio::test]
    async fn b2_overflowing_u64_values_rejected_instead_of_wrapping() {
        let huge = (i64::MAX as u64) + 1;
        assert!(crate::engine::types::split_elapsed_by_day_and_quarter(
            fixed_utc("2026-12-04T15:00:00Z"),
            0,
            huge,
            TimerMode::Focus,
        )
        .is_err());

        let db = SqliteEnginePersistence::open_in_memory().unwrap();
        let bad_snap = PersistedTimerSnapshot {
            topic_id: 1,
            mode: TimerMode::Focus,
            status: TimerStatus::Paused,
            remaining_ms: 1000,
            total_ms: huge,
            current_focus_count: 1,
            total_focus_count: 4,
        };
        assert!(db.commit_checkpoint(vec![], Some(bad_snap)).await.is_err());
        assert!(db.load_snapshot().await.unwrap().is_none());
    }

    #[tokio::test]
    async fn b3_custom_topic_snapshot_recovers_custom_topic_config_without_clean_start() {
        let path = make_temp_db_path("custom_topic_recovery");
        let custom_cfg = TopicTimerConfig {
            id: 0, // assigned by SQLite
            name: "Coding".to_string(),
            focus_time_ms: 50 * 60 * 1000,
            short_break_time_ms: 10 * 60 * 1000,
            long_break_time_ms: 20 * 60 * 1000,
            session_length: 6,
            autostart_next_session: true,
        };

        let coding_id = {
            let db1 = SqliteEnginePersistence::open_file(path.clone()).unwrap();
            let id = db1
                .create_topic_with_config(custom_cfg.clone())
                .await
                .unwrap();
            assert_ne!(id, 1);

            let snap = PersistedTimerSnapshot {
                topic_id: id,
                mode: TimerMode::Focus,
                status: TimerStatus::Running,
                remaining_ms: 42 * 60 * 1000,
                total_ms: 50 * 60 * 1000,
                current_focus_count: 3,
                total_focus_count: 6,
            };
            db1.commit_checkpoint(vec![], Some(snap)).await.unwrap();
            id
        };

        // Restart engine with default topic (id=1): MUST recover Coding (id=coding_id), NOT CleanStart!
        {
            let db2 = Arc::new(SqliteEnginePersistence::open_file(path.clone()).unwrap());
            let (handle, outcome) =
                PomodoroEngineHandle::spawn(TopicTimerConfig::default(), db2, |_| {}).await;
            assert!(matches!(outcome, RecoveryOutcome::Recovered(_)));
            let state = handle.get_state().await.unwrap();
            assert_eq!(state.topic_id, coding_id);
            assert_eq!(state.topic_name, "Coding");
            assert_eq!(state.status, TimerStatus::Paused);
            assert_eq!(state.remaining_ms, 42 * 60 * 1000);
            assert_eq!(state.total_ms, 50 * 60 * 1000);
            assert_eq!(state.current_focus_count, 3);
            assert_eq!(state.total_focus_count, 6);
        }

        cleanup_db(&path);
    }

    #[test]
    fn b4_submillisecond_timestamp_normalized_before_classification_and_serialization() {
        // 12:00:00.000900Z -> normalized to exact 12:00:00.000Z (no fractional ms drift across Q1/Q2 boundary)
        let raw_end = fixed_utc("2026-12-04T12:00:00.000900Z");
        let flush = ElapsedFlush::try_new(
            "boot1-ms".to_string(),
            "boot1".to_string(),
            1,
            TimerMode::Focus,
            60_000,
            raw_end,
            0,
        )
        .unwrap();

        assert_eq!(flush.ended_at_utc, "2026-12-04T12:00:00.000Z");
        assert_eq!(flush.slices_canonical, "2026-12-04:q1:60000");
    }

    #[tokio::test]
    async fn t2_corrupted_snapshot_numeric_bounds_rejected_fail_closed() {
        let invalid_rows: Vec<(&str, i64, i64, i64, i64)> = vec![
            ("negative_remaining", -1, 1000, 1, 4),
            ("zero_total", 0, 0, 1, 4),
            ("remaining_gt_total", 2000, 1000, 1, 4),
            ("zero_focus_count", 500, 1000, 0, 4),
            (
                "u32_overflow_focus_count",
                500,
                1000,
                i64::from(u32::MAX) + 1,
                i64::from(u32::MAX) + 1,
            ),
        ];

        for (label, rem, tot, cur, total_cnt) in invalid_rows {
            let path = make_temp_db_path(label);
            {
                let mut conn = Connection::open(&path).unwrap();
                initialize_and_migrate(&mut conn, true).unwrap();
                conn.execute(
                    "INSERT INTO timer_snapshot
                     (id, schema_version, topic_id, mode, status, remaining_ms, total_ms, current_focus_count, total_focus_count, saved_at_utc)
                     VALUES (1, 1, 1, 'focus', 'paused', ?1, ?2, ?3, ?4, '2026-12-04T00:00:00Z')",
                    params![rem, tot, cur, total_cnt],
                )
                .unwrap();
            }

            let db = Arc::new(SqliteEnginePersistence::open_file(path.clone()).unwrap());
            assert!(
                db.load_snapshot().await.is_err(),
                "expected load_snapshot integrity error for case '{label}'"
            );
            let (handle, outcome) =
                PomodoroEngineHandle::spawn(TopicTimerConfig::default(), db, |_| {}).await;
            assert!(
                matches!(outcome, RecoveryOutcome::Failed(_)),
                "expected fail-closed recovery for case '{label}'"
            );
            assert!(handle.toggle().await.is_err());
            cleanup_db(&path);
        }
    }

    #[tokio::test]
    async fn corrupted_snapshot_triggers_fail_closed_recovery_in_actor() {
        let path = make_temp_db_path("corrupted_snapshot");
        {
            let mut conn = Connection::open(&path).unwrap();
            initialize_and_migrate(&mut conn, true).unwrap();
            // Simulate corruption: disable FK temporarily and insert snapshot pointing to missing topic_id=999
            conn.pragma_update(None, "foreign_keys", "OFF").unwrap();
            conn.execute(
                "INSERT INTO timer_snapshot
                 (id, schema_version, topic_id, mode, status, remaining_ms, total_ms, current_focus_count, total_focus_count, saved_at_utc)
                 VALUES (1, 1, 999, 'focus', 'paused', 1000, 2000, 1, 4, '2026-12-04T00:00:00Z')",
                [],
            )
            .unwrap();
        }

        let db = Arc::new(SqliteEnginePersistence::open_file(path.clone()).unwrap());
        let (handle, outcome) =
            PomodoroEngineHandle::spawn(TopicTimerConfig::default(), db, |_| {}).await;
        assert!(matches!(outcome, RecoveryOutcome::Failed(_)));
        assert!(handle.toggle().await.is_err());
        cleanup_db(&path);
    }

    #[tokio::test]
    async fn stat_accumulation_overflow_fails_and_rolls_back_entire_transaction() {
        let path = make_temp_db_path("stat_overflow");
        let near_max = i64::MAX - 10_000;
        {
            let mut conn = Connection::open(&path).unwrap();
            initialize_and_migrate(&mut conn, true).unwrap();
            conn.execute(
                "INSERT INTO stat (date, topic_id, focus_time_q1_ms, focus_time_q2_ms, focus_time_q3_ms, focus_time_q4_ms, break_time_ms)
                 VALUES ('2026-12-04', 1, ?1, 0, 0, 0, 0)",
                params![near_max],
            )
            .unwrap();
        }

        let db = SqliteEnginePersistence::open_file(path.clone()).unwrap();
        // Adding 60_000ms to (i64::MAX - 10_000) overflows i64::MAX
        let overflow_flush = ElapsedFlush::new(
            "boot1-ovf".to_string(),
            "boot1".to_string(),
            1,
            TimerMode::Focus,
            60_000,
            fixed_utc("2026-12-04T15:00:00Z"),
            -10_800, // Q1 on 2026-12-04
        );
        let snap = PersistedTimerSnapshot {
            topic_id: 1,
            mode: TimerMode::Focus,
            status: TimerStatus::Paused,
            remaining_ms: 1_000_000,
            total_ms: 1_500_000,
            current_focus_count: 1,
            total_focus_count: 4,
        };

        let err = db
            .commit_checkpoint(vec![overflow_flush], Some(snap))
            .await
            .unwrap_err();
        assert!(err.contains("overflow"), "unexpected error: {err}");

        // Entire transaction must have rolled back: stat untouched (and still integer),
        // applied_flush still empty, and timer_snapshot still None.
        let stat = db.get_stat("2026-12-04", 1).await.unwrap().unwrap();
        assert_eq!(stat.focus_time_q1_ms, near_max as u64);
        assert_eq!(db.count_applied_flushes().await.unwrap(), 0);
        assert!(db.load_snapshot().await.unwrap().is_none());

        cleanup_db(&path);
    }
}
