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

use chrono::Utc;
use rusqlite::{Connection, OptionalExtension};

pub const CURRENT_SCHEMA_VERSION: i64 = 1;
pub const TIMER_SNAPSHOT_SCHEMA_VERSION: i64 = 1;

const MIGRATION_V1_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS schema_migrations (
  version INTEGER PRIMARY KEY,
  applied_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS topic (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL COLLATE NOCASE UNIQUE,
  color_hex TEXT NOT NULL DEFAULT '#4C662B',
  shape TEXT NOT NULL DEFAULT 'COOKIE_7_SIDED',
  focus_time_ms INTEGER NOT NULL DEFAULT 1500000,
  short_break_time_ms INTEGER NOT NULL DEFAULT 300000,
  long_break_time_ms INTEGER NOT NULL DEFAULT 900000,
  session_length INTEGER NOT NULL DEFAULT 4,
  autostart_next_session INTEGER NOT NULL DEFAULT 0,
  dnd_enabled INTEGER NOT NULL DEFAULT 0
);

INSERT OR IGNORE INTO topic (id, name) VALUES (1, 'Default');

CREATE TRIGGER IF NOT EXISTS prevent_delete_default_topic
BEFORE DELETE ON topic
WHEN OLD.id = 1
BEGIN
  SELECT RAISE(ABORT, 'Default topic (id=1) cannot be deleted');
END;

CREATE TABLE IF NOT EXISTS stat (
  date TEXT NOT NULL,
  topic_id INTEGER NOT NULL,
  focus_time_q1_ms INTEGER NOT NULL DEFAULT 0,
  focus_time_q2_ms INTEGER NOT NULL DEFAULT 0,
  focus_time_q3_ms INTEGER NOT NULL DEFAULT 0,
  focus_time_q4_ms INTEGER NOT NULL DEFAULT 0,
  break_time_ms INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (date, topic_id),
  FOREIGN KEY (topic_id) REFERENCES topic(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_stat_topic_id ON stat(topic_id);

CREATE TABLE IF NOT EXISTS preferences (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS timer_snapshot (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  schema_version INTEGER NOT NULL DEFAULT 1,
  topic_id INTEGER NOT NULL,
  mode TEXT NOT NULL,
  status TEXT NOT NULL,
  remaining_ms INTEGER NOT NULL,
  total_ms INTEGER NOT NULL,
  current_focus_count INTEGER NOT NULL,
  total_focus_count INTEGER NOT NULL,
  saved_at_utc TEXT NOT NULL,
  FOREIGN KEY (topic_id) REFERENCES topic(id) ON DELETE RESTRICT
);

CREATE TABLE IF NOT EXISTS applied_flush (
  flush_id TEXT PRIMARY KEY,
  boot_id TEXT NOT NULL,
  topic_id INTEGER NOT NULL,
  mode TEXT NOT NULL,
  elapsed_ms INTEGER NOT NULL,
  ended_at_utc TEXT NOT NULL,
  utc_offset_seconds INTEGER NOT NULL,
  classifier_version INTEGER NOT NULL DEFAULT 1,
  slices_canonical TEXT NOT NULL,
  applied_at_utc TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS widget_settings (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  x INTEGER,
  y INTEGER,
  monitor_id TEXT,
  width INTEGER NOT NULL DEFAULT 280,
  height INTEGER NOT NULL DEFAULT 140,
  size_preset TEXT NOT NULL DEFAULT 'medium',
  position_preset TEXT NOT NULL DEFAULT 'top_right',
  always_on_top INTEGER NOT NULL DEFAULT 1,
  click_through INTEGER NOT NULL DEFAULT 1,
  mode TEXT NOT NULL DEFAULT 'presentation',
  visible INTEGER NOT NULL DEFAULT 0
);
"#;

/// Reads the highest applied migration version without writing to the database.
pub fn read_schema_version(conn: &Connection) -> Result<i64, String> {
    let table_exists: Option<String> = conn
        .query_row(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name = 'schema_migrations'",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("Failed to inspect schema_migrations: {e}"))?;

    if table_exists.is_none() {
        return Ok(0);
    }

    let version: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )
        .map_err(|e| format!("Failed to read schema version: {e}"))?;

    Ok(version)
}

/// Applies the strict S3.2 startup sequence:
/// 1. Connection-local pragmas (`foreign_keys`, `busy_timeout`) — no file writes.
/// 2. Validate `schema_migrations` and reject future versions BEFORE WAL or DDL.
/// 3. Configure WAL outside any transaction (only for file-backed databases).
/// 4. Run pending migrations inside per-version transactions.
pub fn initialize_and_migrate(conn: &mut Connection, is_file_backed: bool) -> Result<(), String> {
    initialize_and_migrate_inner(conn, is_file_backed, false)
}

#[cfg(test)]
pub(crate) fn initialize_and_migrate_with_fault(
    conn: &mut Connection,
    is_file_backed: bool,
    fail_before_v1_record: bool,
) -> Result<(), String> {
    initialize_and_migrate_inner(conn, is_file_backed, fail_before_v1_record)
}

fn initialize_and_migrate_inner(
    conn: &mut Connection,
    is_file_backed: bool,
    fail_before_v1_record: bool,
) -> Result<(), String> {
    conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000;")
        .map_err(|e| format!("Failed to configure connection pragmas: {e}"))?;

    let existing_version = read_schema_version(conn)?;
    if existing_version > CURRENT_SCHEMA_VERSION {
        return Err(format!(
            "Unsupported database schema version {existing_version} (max supported: {CURRENT_SCHEMA_VERSION})"
        ));
    }

    if is_file_backed {
        let mode: String = conn
            .pragma_query_value(None, "journal_mode", |row| row.get(0))
            .map_err(|e| format!("Failed to query journal_mode: {e}"))?;
        if !mode.eq_ignore_ascii_case("wal") {
            let new_mode: String = conn
                .pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))
                .map_err(|e| format!("Failed to enable WAL journal_mode: {e}"))?;
            if !new_mode.eq_ignore_ascii_case("wal") {
                return Err(format!("Expected WAL journal_mode, got {new_mode}"));
            }
        }
    }

    if existing_version < 1 {
        apply_migration_v1(conn, fail_before_v1_record)?;
    }

    Ok(())
}

fn apply_migration_v1(conn: &mut Connection, fail_before_record: bool) -> Result<(), String> {
    let tx = conn
        .transaction()
        .map_err(|e| format!("Failed to begin migration v1 transaction: {e}"))?;
    tx.execute_batch(MIGRATION_V1_SQL)
        .map_err(|e| format!("Failed to execute migration v1 DDL: {e}"))?;
    if fail_before_record {
        return Err(
            "Injected failure during migration v1 before recording schema version".to_string(),
        );
    }
    tx.execute(
        "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
        rusqlite::params![1i64, Utc::now().to_rfc3339()],
    )
    .map_err(|e| format!("Failed to record migration v1: {e}"))?;
    tx.commit()
        .map_err(|e| format!("Failed to commit migration v1: {e}"))?;
    Ok(())
}
