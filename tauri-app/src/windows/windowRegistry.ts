/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { getCurrentWindowLabel, type WindowRole } from "../lib/tauri";

/**
 * Resolves which independent window view should be rendered.
 * Supports both Tauri window labels (`main`, `widget`) and URL paths/hashes
 * so future independent windows can mount isolated components cleanly.
 */
export function resolveWindowRole(): WindowRole {
  const label = getCurrentWindowLabel();
  if (label === "widget") {
    return "pomodoro_widget";
  }

  if (typeof window !== "undefined") {
    const { pathname, hash } = window.location;
    if (pathname.startsWith("/widget") || hash.startsWith("#/widget")) {
      return "pomodoro_widget";
    }
  }

  return "main";
}
