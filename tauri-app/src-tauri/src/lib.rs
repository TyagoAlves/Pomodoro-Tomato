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

pub mod audio;
pub mod bootstrap;
pub mod db;
pub mod engine;
pub mod windows;

use std::collections::BTreeMap;
use std::sync::Arc;

use audio::{AlarmAudioSettings, AudioNotifier, AudioStatus, RodioAudioEngine};
use bootstrap::{bootstrap_runtime, BootstrapReadiness};
use db::repository::{
    SqliteDomainRepository, StatsPeriod, StatsRangeResult, StatsSummary, TopicRecord,
    TopicUpsertInput, WidgetSettingsRecord,
};
use db::SqliteTarget;
use engine::types::{TimerSnapshot, TopicTimerConfig};
use engine::{PomodoroEngineHandle, TIMER_STATE_EVENT};
use serde::Serialize;
use tauri::{Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};
use windows::{
    compute_preset_position, preset_dimensions, window_blueprints, MonitorInfo, WindowBlueprint,
    WIDGET_WINDOW_LABEL,
};

pub const PREFERENCES_UPDATED_EVENT: &str = "preferences:updated";
pub const WIDGET_SETTINGS_UPDATED_EVENT: &str = "widget:settings-updated";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreferenceUpdatedPayload {
    pub key: String,
    pub value: String,
}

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
        migration_phase: "S4.2",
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

#[tauri::command]
async fn list_topics(
    repo: tauri::State<'_, SqliteDomainRepository>,
) -> Result<Vec<TopicRecord>, String> {
    repo.list_topics().await
}

#[tauri::command]
async fn create_topic(
    input: TopicUpsertInput,
    repo: tauri::State<'_, SqliteDomainRepository>,
) -> Result<TopicRecord, String> {
    repo.create_topic(input).await
}

#[tauri::command]
async fn update_topic(
    id: i64,
    input: TopicUpsertInput,
    engine: tauri::State<'_, PomodoroEngineHandle>,
    repo: tauri::State<'_, SqliteDomainRepository>,
) -> Result<TopicRecord, String> {
    engine
        .update_topic_coordinated(id, input, Arc::new(repo.inner().clone()))
        .await
}

#[tauri::command]
async fn delete_topic(
    topic_id: i64,
    engine: tauri::State<'_, PomodoroEngineHandle>,
    repo: tauri::State<'_, SqliteDomainRepository>,
) -> Result<(), String> {
    engine
        .delete_topic_coordinated(topic_id, Arc::new(repo.inner().clone()))
        .await
}

#[tauri::command]
async fn get_preference(
    key: String,
    repo: tauri::State<'_, SqliteDomainRepository>,
) -> Result<Option<String>, String> {
    repo.get_preference(key).await
}

#[tauri::command]
async fn get_all_preferences(
    repo: tauri::State<'_, SqliteDomainRepository>,
) -> Result<BTreeMap<String, String>, String> {
    repo.get_all_preferences().await
}

#[tauri::command]
async fn set_preference(
    key: String,
    value: String,
    app: tauri::AppHandle,
    repo: tauri::State<'_, SqliteDomainRepository>,
) -> Result<(), String> {
    repo.set_preference(key.clone(), value.clone()).await?;
    let _ = app.emit(
        PREFERENCES_UPDATED_EVENT,
        PreferenceUpdatedPayload { key, value },
    );
    Ok(())
}

#[tauri::command]
async fn get_stats_summary(
    period: StatsPeriod,
    topic_id: Option<i64>,
    repo: tauri::State<'_, SqliteDomainRepository>,
) -> Result<StatsSummary, String> {
    repo.get_stats_summary(period, topic_id).await
}

#[tauri::command]
async fn get_stats_range(
    start_date: String,
    end_date: String,
    topic_id: Option<i64>,
    repo: tauri::State<'_, SqliteDomainRepository>,
) -> Result<StatsRangeResult, String> {
    repo.get_stats_range(start_date, end_date, topic_id).await
}

#[tauri::command]
fn get_audio_status(audio: tauri::State<'_, RodioAudioEngine>) -> AudioStatus {
    audio.audio_status()
}

#[tauri::command]
async fn preview_alarm(
    sound: Option<String>,
    volume: Option<u8>,
    engine: tauri::State<'_, PomodoroEngineHandle>,
    repo: tauri::State<'_, SqliteDomainRepository>,
) -> Result<(), String> {
    let prefs = repo.get_all_preferences().await?;
    let mut settings = AlarmAudioSettings::from_preferences(&prefs);
    if let Some(s) = sound {
        let trimmed = s.trim().to_string();
        if !trimmed.is_empty() {
            settings.sound = trimmed;
        }
    }
    if let Some(v) = volume {
        settings.volume = v.min(100);
    }
    settings.loop_alarm = false;
    engine.preview_alarm(settings).await
}

#[tauri::command]
fn stop_alarm_preview(audio: tauri::State<'_, RodioAudioEngine>) {
    audio.stop_preview();
}

fn collect_monitors(app: &tauri::AppHandle) -> Vec<MonitorInfo> {
    let primary_name = app
        .primary_monitor()
        .ok()
        .flatten()
        .and_then(|m| m.name().cloned());
    let monitors = app.available_monitors().unwrap_or_default();
    monitors
        .into_iter()
        .enumerate()
        .map(|(idx, m)| {
            let name = m
                .name()
                .cloned()
                .unwrap_or_else(|| format!("Monitor {}", idx + 1));
            let pos = m.position();
            let size = m.size();
            let is_primary = primary_name
                .as_deref()
                .map(|p| p == name.as_str())
                .unwrap_or(idx == 0);
            MonitorInfo {
                id: format!("monitor-{idx}"),
                name,
                x: pos.x,
                y: pos.y,
                width: size.width,
                height: size.height,
                scale_factor: m.scale_factor(),
                is_primary,
            }
        })
        .collect()
}

fn apply_widget_window_settings(
    app: &tauri::AppHandle,
    win: &tauri::WebviewWindow,
    settings: &WidgetSettingsRecord,
) {
    let (w, h) = if settings.size_preset == "custom" {
        (settings.width, settings.height)
    } else {
        preset_dimensions(&settings.size_preset)
    };
    let _ = win.set_size(LogicalSize::new(f64::from(w), f64::from(h)));
    let _ = win.set_always_on_top(settings.always_on_top);

    let ignore_cursor = settings.mode == "presentation" && settings.click_through;
    let _ = win.set_ignore_cursor_events(ignore_cursor);

    let monitors = collect_monitors(app);
    let target_monitor = settings
        .monitor_id
        .as_deref()
        .and_then(|id| monitors.iter().find(|m| m.id == id))
        .or_else(|| monitors.iter().find(|m| m.is_primary))
        .or_else(|| monitors.first());

    if settings.position_preset == "custom" {
        if let (Some(x), Some(y)) = (settings.x, settings.y) {
            let _ = win.set_position(PhysicalPosition::new(x, y));
        }
    } else if let Some(mon) = target_monitor {
        let (x, y) = compute_preset_position(mon, &settings.position_preset, w, h);
        let _ = win.set_position(PhysicalPosition::new(x, y));
    }
}

#[tauri::command]
fn list_monitors(app: tauri::AppHandle) -> Vec<MonitorInfo> {
    collect_monitors(&app)
}

#[tauri::command]
async fn get_widget_settings(
    repo: tauri::State<'_, SqliteDomainRepository>,
) -> Result<WidgetSettingsRecord, String> {
    repo.get_widget_settings().await
}

#[tauri::command]
async fn update_widget_settings(
    mut settings: WidgetSettingsRecord,
    app: tauri::AppHandle,
    repo: tauri::State<'_, SqliteDomainRepository>,
) -> Result<WidgetSettingsRecord, String> {
    if settings.size_preset != "custom" {
        let (w, h) = preset_dimensions(&settings.size_preset);
        settings.width = w;
        settings.height = h;
    }
    let saved = repo.save_widget_settings(settings).await?;
    if let Some(win) = app.get_webview_window(WIDGET_WINDOW_LABEL) {
        apply_widget_window_settings(&app, &win, &saved);
    }
    let _ = app.emit(WIDGET_SETTINGS_UPDATED_EVENT, &saved);
    Ok(saved)
}

#[tauri::command]
async fn open_widget(
    app: tauri::AppHandle,
    repo: tauri::State<'_, SqliteDomainRepository>,
) -> Result<WidgetSettingsRecord, String> {
    let mut settings = repo.get_widget_settings().await?;
    settings.visible = true;
    let saved = repo.save_widget_settings(settings).await?;

    if let Some(existing) = app.get_webview_window(WIDGET_WINDOW_LABEL) {
        apply_widget_window_settings(&app, &existing, &saved);
        let _ = existing.show();
        let _ = existing.set_focus();
    } else {
        let (w, h) = if saved.size_preset == "custom" {
            (saved.width, saved.height)
        } else {
            preset_dimensions(&saved.size_preset)
        };
        let win = WebviewWindowBuilder::new(
            &app,
            WIDGET_WINDOW_LABEL,
            WebviewUrl::App("index.html".into()),
        )
        .title("Tomato Widget")
        .inner_size(f64::from(w), f64::from(h))
        .transparent(true)
        .decorations(false)
        .always_on_top(saved.always_on_top)
        .skip_taskbar(false)
        .resizable(true)
        .shadow(false)
        .build()
        .map_err(|e| format!("Failed to create floating widget window: {e}"))?;

        apply_widget_window_settings(&app, &win, &saved);
    }

    let _ = app.emit(WIDGET_SETTINGS_UPDATED_EVENT, &saved);
    Ok(saved)
}

#[tauri::command]
async fn close_widget(
    app: tauri::AppHandle,
    repo: tauri::State<'_, SqliteDomainRepository>,
) -> Result<WidgetSettingsRecord, String> {
    if let Some(existing) = app.get_webview_window(WIDGET_WINDOW_LABEL) {
        let _ = existing.close();
    }
    let mut settings = repo.get_widget_settings().await?;
    settings.visible = false;
    let saved = repo.save_widget_settings(settings).await?;
    let _ = app.emit(WIDGET_SETTINGS_UPDATED_EVENT, &saved);
    Ok(saved)
}

#[tauri::command]
async fn reset_widget_position(
    app: tauri::AppHandle,
    repo: tauri::State<'_, SqliteDomainRepository>,
) -> Result<WidgetSettingsRecord, String> {
    let mut settings = repo.get_widget_settings().await?;
    settings.x = None;
    settings.y = None;
    settings.monitor_id = None;
    settings.position_preset = "top_right".to_string();
    settings.mode = "edit".to_string();
    settings.click_through = false;
    let saved = repo.save_widget_settings(settings).await?;
    if let Some(win) = app.get_webview_window(WIDGET_WINDOW_LABEL) {
        apply_widget_window_settings(&app, &win, &saved);
    }
    let _ = app.emit(WIDGET_SETTINGS_UPDATED_EVENT, &saved);
    Ok(saved)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir().map_err(|err| {
                Box::new(std::io::Error::other(format!(
                    "Bootstrap failed: unable to resolve app_data_dir: {err}"
                )))
            })?;
            let db_path = app_data_dir.join("tomato.db");
            let app_handle = app.handle().clone();

            let readiness = tauri::async_runtime::block_on(bootstrap_runtime(
                SqliteTarget::File(db_path),
                move |snapshot| {
                    let _ = app_handle.emit(TIMER_STATE_EVENT, snapshot);
                },
            ));

            match readiness {
                BootstrapReadiness::Ready(bundle) => {
                    app.manage(bundle.engine);
                    app.manage(bundle.repository);
                    app.manage(bundle.persistence);
                    app.manage(bundle.audio);
                    Ok(())
                }
                BootstrapReadiness::Failed(reason) => Err(Box::new(std::io::Error::other(
                    format!("Bootstrap failed (fail-closed): {reason}"),
                ))),
                BootstrapReadiness::Timeout => Err(Box::new(std::io::Error::other(
                    "Bootstrap failed (fail-closed): readiness barrier timed out",
                ))),
            }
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
            set_active_topic,
            list_topics,
            create_topic,
            update_topic,
            delete_topic,
            get_preference,
            get_all_preferences,
            set_preference,
            get_stats_summary,
            get_stats_range,
            get_audio_status,
            preview_alarm,
            stop_alarm_preview,
            list_monitors,
            get_widget_settings,
            update_widget_settings,
            open_widget,
            close_widget,
            reset_widget_position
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
        assert_eq!(meta.migration_phase, "S4.2");
    }
}
