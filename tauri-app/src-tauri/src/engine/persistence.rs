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

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use super::types::{ElapsedFlush, PersistedTimerSnapshot, TopicTimerConfig};

pub type PersistenceFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'a>>;

/// Asynchronous abstract persistence boundary for the Pomodoro engine (S3.1).
/// Designed so the S3.2 dedicated SQLite actor can await responses via oneshot channels
/// without ever blocking Tokio worker threads.
pub trait EnginePersistence: Send + Sync {
    /// Atomically flushes all pending elapsed deltas (if any) and updates the continuity snapshot.
    fn commit_checkpoint(
        &self,
        flushes: Vec<ElapsedFlush>,
        snapshot: Option<PersistedTimerSnapshot>,
    ) -> PersistenceFuture<'_, ()>;

    /// Loads the last persisted operational snapshot for restart recovery.
    fn load_snapshot(&self) -> PersistenceFuture<'_, Option<PersistedTimerSnapshot>>;

    /// Loads the persisted configuration of a topic referenced during snapshot recovery (B3).
    fn load_topic_config(&self, topic_id: i64) -> PersistenceFuture<'_, Option<TopicTimerConfig>>;
}

/// Zero-cost persistence adapter for S3.1 runtime before SQLite is introduced.
#[derive(Debug, Default)]
pub struct NoopPersistence;

impl EnginePersistence for NoopPersistence {
    fn commit_checkpoint(
        &self,
        _flushes: Vec<ElapsedFlush>,
        _snapshot: Option<PersistedTimerSnapshot>,
    ) -> PersistenceFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }

    fn load_snapshot(&self) -> PersistenceFuture<'_, Option<PersistedTimerSnapshot>> {
        Box::pin(async { Ok(None) })
    }

    fn load_topic_config(&self, _topic_id: i64) -> PersistenceFuture<'_, Option<TopicTimerConfig>> {
        Box::pin(async { Ok(None) })
    }
}

/// Deterministic in-memory persistence adapter used for S3.1 unit, failure, and recovery tests.
#[derive(Debug, Default, Clone)]
pub struct InMemoryPersistence {
    inner: Arc<Mutex<InMemoryState>>,
}

#[derive(Debug, Default)]
struct InMemoryState {
    flushes: Vec<ElapsedFlush>,
    snapshot: Option<PersistedTimerSnapshot>,
    topics: Vec<TopicTimerConfig>,
    commit_attempts: u32,
    failed_commits: u32,
    fail_next_commit: Option<String>,
    fail_load: Option<String>,
}

impl InMemoryPersistence {
    pub fn new() -> Self {
        let store = Self::default();
        if let Ok(mut guard) = store.inner.lock() {
            guard.topics.push(TopicTimerConfig::default());
        }
        store
    }

    pub fn register_topic(&self, topic: TopicTimerConfig) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.topics.retain(|t| t.id != topic.id);
            guard.topics.push(topic);
        }
    }

    pub fn with_snapshot(snapshot: PersistedTimerSnapshot) -> Self {
        let store = Self::new();
        if let Ok(mut guard) = store.inner.lock() {
            guard.snapshot = Some(snapshot);
        }
        store
    }

    pub fn with_load_error(message: impl Into<String>) -> Self {
        let store = Self::new();
        if let Ok(mut guard) = store.inner.lock() {
            guard.fail_load = Some(message.into());
        }
        store
    }

    pub fn set_fail_next_commit(&self, message: Option<String>) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.fail_next_commit = message;
        }
    }

    pub fn recorded_flushes(&self) -> Vec<ElapsedFlush> {
        self.inner
            .lock()
            .map(|g| g.flushes.clone())
            .unwrap_or_default()
    }

    pub fn total_flushed_ms(&self) -> u64 {
        self.recorded_flushes().iter().map(|f| f.elapsed_ms).sum()
    }

    pub fn commit_attempts(&self) -> u32 {
        self.inner.lock().map(|g| g.commit_attempts).unwrap_or(0)
    }

    pub fn failed_commits(&self) -> u32 {
        self.inner.lock().map(|g| g.failed_commits).unwrap_or(0)
    }

    pub fn stored_snapshot(&self) -> Option<PersistedTimerSnapshot> {
        self.inner.lock().ok().and_then(|g| g.snapshot.clone())
    }
}

impl EnginePersistence for InMemoryPersistence {
    fn commit_checkpoint(
        &self,
        flushes: Vec<ElapsedFlush>,
        snapshot: Option<PersistedTimerSnapshot>,
    ) -> PersistenceFuture<'_, ()> {
        let result = (|| {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| "InMemoryPersistence mutex poisoned".to_string())?;
            guard.commit_attempts += 1;
            if let Some(err) = guard.fail_next_commit.take() {
                guard.failed_commits += 1;
                return Err(err);
            }
            for delta in flushes {
                if delta.elapsed_ms > 0 {
                    guard.flushes.push(delta);
                }
            }
            guard.snapshot = snapshot;
            Ok(())
        })();
        Box::pin(async move { result })
    }

    fn load_snapshot(&self) -> PersistenceFuture<'_, Option<PersistedTimerSnapshot>> {
        let result = (|| {
            let guard = self
                .inner
                .lock()
                .map_err(|_| "InMemoryPersistence mutex poisoned".to_string())?;
            if let Some(ref err) = guard.fail_load {
                return Err(err.clone());
            }
            Ok(guard.snapshot.clone())
        })();
        Box::pin(async move { result })
    }

    fn load_topic_config(&self, topic_id: i64) -> PersistenceFuture<'_, Option<TopicTimerConfig>> {
        let result = (|| {
            let guard = self
                .inner
                .lock()
                .map_err(|_| "InMemoryPersistence mutex poisoned".to_string())?;
            if let Some(ref err) = guard.fail_load {
                return Err(err.clone());
            }
            Ok(guard.topics.iter().find(|t| t.id == topic_id).cloned())
        })();
        Box::pin(async move { result })
    }
}
