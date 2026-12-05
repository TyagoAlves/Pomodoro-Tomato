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

use serde::Serialize;

/// Logical role for independent desktop windows managed by Tomato.
/// Additional independent windows (e.g. floating transparent Pomodoro widget)
/// can be registered here without coupling them to the main window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowRole {
    Main,
    PomodoroWidget,
}

/// Declarative blueprint describing a desktop window in Tomato's multi-window architecture.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowBlueprint {
    pub label: &'static str,
    pub role: WindowRole,
    pub title: &'static str,
    pub route: &'static str,
    pub width: f64,
    pub height: f64,
    pub transparent: bool,
    pub decorations: bool,
    pub always_on_top: bool,
    pub click_through_capable: bool,
    pub obs_independent_capture: bool,
    pub implemented: bool,
}

pub const MAIN_WINDOW_LABEL: &str = "main";
pub const WIDGET_WINDOW_LABEL: &str = "widget";

/// Returns the catalog of windows supported or planned by the Tauri desktop shell.
pub fn window_blueprints() -> Vec<WindowBlueprint> {
    vec![
        WindowBlueprint {
            label: MAIN_WINDOW_LABEL,
            role: WindowRole::Main,
            title: "Tomato",
            route: "/",
            width: 1024.0,
            height: 700.0,
            transparent: false,
            decorations: true,
            always_on_top: false,
            click_through_capable: false,
            obs_independent_capture: false,
            implemented: true,
        },
        WindowBlueprint {
            label: WIDGET_WINDOW_LABEL,
            role: WindowRole::PomodoroWidget,
            title: "Tomato Widget",
            route: "/widget",
            width: 280.0,
            height: 140.0,
            transparent: true,
            decorations: false,
            always_on_top: true,
            click_through_capable: true,
            obs_independent_capture: true,
            implemented: true,
        },
    ]
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub id: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale_factor: f64,
    pub is_primary: bool,
}

pub fn preset_dimensions(size_preset: &str) -> (u32, u32) {
    match size_preset {
        "small" => (220, 110),
        "large" => (360, 175),
        _ => (280, 140),
    }
}

pub fn compute_preset_position(
    monitor: &MonitorInfo,
    position_preset: &str,
    width: u32,
    height: u32,
) -> (i32, i32) {
    let margin: i32 = 24;
    let w = i32::try_from(width).unwrap_or(280);
    let h = i32::try_from(height).unwrap_or(140);
    let mon_w = i32::try_from(monitor.width).unwrap_or(1920);
    let mon_h = i32::try_from(monitor.height).unwrap_or(1080);

    match position_preset {
        "top_left" => (monitor.x + margin, monitor.y + margin),
        "bottom_left" => (
            monitor.x + margin,
            monitor.y + (mon_h - h - margin).max(margin),
        ),
        "bottom_right" => (
            monitor.x + (mon_w - w - margin).max(margin),
            monitor.y + (mon_h - h - margin).max(margin),
        ),
        _ => (
            monitor.x + (mon_w - w - margin).max(margin),
            monitor.y + margin,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blueprints_include_main_and_future_widget() {
        let blueprints = window_blueprints();
        assert_eq!(blueprints.len(), 2);

        let main = blueprints
            .iter()
            .find(|w| w.label == MAIN_WINDOW_LABEL)
            .expect("main window blueprint must exist");
        assert!(main.implemented);
        assert_eq!(main.role, WindowRole::Main);

        let widget = blueprints
            .iter()
            .find(|w| w.label == WIDGET_WINDOW_LABEL)
            .expect("widget window blueprint must exist");
        assert!(widget.implemented);
        assert!(widget.transparent);
        assert!(widget.always_on_top);
        assert!(widget.click_through_capable);
        assert!(widget.obs_independent_capture);
    }

    #[test]
    fn widget_presets_compute_bounded_positions_on_target_monitor() {
        let monitor = MonitorInfo {
            id: "mon-0".to_string(),
            name: "Primary".to_string(),
            x: 1920,
            y: 0,
            width: 1920,
            height: 1080,
            scale_factor: 1.0,
            is_primary: true,
        };
        assert_eq!(preset_dimensions("small"), (220, 110));
        assert_eq!(preset_dimensions("medium"), (280, 140));
        assert_eq!(preset_dimensions("large"), (360, 175));

        assert_eq!(
            compute_preset_position(&monitor, "top_left", 280, 140),
            (1944, 24)
        );
        assert_eq!(
            compute_preset_position(&monitor, "top_right", 280, 140),
            (1920 + 1920 - 280 - 24, 24)
        );
        assert_eq!(
            compute_preset_position(&monitor, "bottom_right", 280, 140),
            (1920 + 1920 - 280 - 24, 1080 - 140 - 24)
        );
    }
}
