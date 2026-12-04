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

pub mod windows;

use serde::Serialize;
use tauri::Manager;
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
        migration_phase: "S1",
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_app_metadata,
            get_window_blueprints,
            get_open_windows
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
        assert_eq!(meta.migration_phase, "S1");
    }
}
