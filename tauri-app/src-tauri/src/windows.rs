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
            implemented: false,
        },
    ]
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
        assert!(!widget.implemented);
        assert!(widget.transparent);
        assert!(widget.always_on_top);
        assert!(widget.click_through_capable);
        assert!(widget.obs_independent_capture);
    }
}
