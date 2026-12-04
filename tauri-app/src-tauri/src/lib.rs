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

pub mod db;
pub mod engine;
pub mod windows;

use std::sync::Arc;

use engine::persistence::NoopPersistence;
use engine::types::{RecoveryOutcome, TimerSnapshot, TopicTimerConfig};
use engine::{PomodoroEngineHandle, TIMER_STATE_EVENT};
use serde::Serialize;
use tauri::{Emitter, Manager};
use windows::{window_blueprints, WindowBlueprint};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppMetadata {
    pub name: &'static str,
    pub version: &'static str,
    pub license: &'static str,
    pub original_author: &'static str,
    pub migration_phase: &'static str,
}

pub fn build_app_metadata() -> AppMetadata {
    AppMetadata {
        name: "Tomato",
        version: env!("CARGO_PKG_VERSION"),
        license: "GPL-3.0-or-later",
        original_author: "Nishant Mishra",
        migration_phase: "S3.1",
    }
}

#[tauri::command]
fn get_app_metadata() -> AppMetadata {
    build_app_metadata()
}

#[tauri::command]
fn get_window_blueprints() -> Vec<WindowBlueprint> {
    window_blueprints()
}

#[tauri::command]
fn get_open_windows(app: tauri::AppHandle) -> Vec<String> {
    let mut labels: Vec<String> = app.webview_windows().keys().cloned().collect();
    labels.sort();
    labels
}

#[tauri::command]
async fn get_timer_state(
    engine: tauri::State<'_, PomodoroEngineHandle>,
) -> Result<TimerSnapshot, String> {
    engine.get_state().await
}

#[tauri::command]
async fn toggle_timer(
    engine: tauri::State<'_, PomodoroEngineHandle>,
) -> Result<TimerSnapshot, String> {
    engine.toggle().await
}

#[tauri::command]
async fn reset_timer(
    engine: tauri::State<'_, PomodoroEngineHandle>,
) -> Result<TimerSnapshot, String> {
    engine.reset().await
}

#[tauri::command]
async fn undo_reset(
    engine: tauri::State<'_, PomodoroEngineHandle>,
) -> Result<TimerSnapshot, String> {
    engine.undo_reset().await
}

#[tauri::command]
async fn skip_timer(
    engine: tauri::State<'_, PomodoroEngineHandle>,
) -> Result<TimerSnapshot, String> {
    engine.skip().await
}

#[tauri::command]
async fn stop_alarm(
    engine: tauri::State<'_, PomodoroEngineHandle>,
) -> Result<TimerSnapshot, String> {
    engine.stop_alarm().await
}

#[tauri::command]
async fn set_active_topic(
    topic: TopicTimerConfig,
    engine: tauri::State<'_, PomodoroEngineHandle>,
) -> Result<TimerSnapshot, String> {
    engine.set_topic(topic).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let app_handle = app.handle().clone();
            let (engine_handle, recovery_outcome) = tauri::async_runtime::block_on(async move {
                PomodoroEngineHandle::spawn(
                    TopicTimerConfig::default(),
                    Arc::new(NoopPersistence),
                    move |snapshot| {
                        let _ = app_handle.emit(TIMER_STATE_EVENT, snapshot);
                    },
                )
                .await
            });
            if let RecoveryOutcome::Failed(err) = recovery_outcome {
                eprintln!("[tomato-engine] startup recovery failed: {err}");
            }
            app.manage(engine_handle);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_app_metadata,
            get_window_blueprints,
            get_open_windows,
            get_timer_state,
            toggle_timer,
            reset_timer,
            undo_reset,
            skip_timer,
            stop_alarm,
            set_active_topic
        ])
        .run(tauri::generate_context!())
        .expect("error while running Tomato Tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_preserves_gpl_and_author() {
        let meta = build_app_metadata();
        assert_eq!(meta.name, "Tomato");
        assert_eq!(meta.license, "GPL-3.0-or-later");
        assert_eq!(meta.original_author, "Nishant Mishra");
        assert_eq!(meta.migration_phase, "S3.1");
    }
}
