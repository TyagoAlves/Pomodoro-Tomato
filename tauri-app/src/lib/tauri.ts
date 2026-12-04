/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

export interface AppMetadata {
  name: string;
  version: string;
  license: string;
  originalAuthor: string;
  migrationPhase: string;
}

export type WindowRole = "main" | "pomodoro_widget";

export interface WindowBlueprint {
  label: string;
  role: WindowRole;
  title: string;
  route: string;
  width: number;
  height: number;
  transparent: boolean;
  decorations: boolean;
  alwaysOnTop: boolean;
  clickThroughCapable: boolean;
  obsIndependentCapture: boolean;
  implemented: boolean;
}

const FALLBACK_METADATA: AppMetadata = {
  name: "Tomato",
  version: "0.1.0",
  license: "GPL-3.0-or-later",
  originalAuthor: "Nishant Mishra",
  migrationPhase: "S1",
};

const FALLBACK_BLUEPRINTS: WindowBlueprint[] = [
  {
    label: "main",
    role: "main",
    title: "Tomato",
    route: "/",
    width: 1024,
    height: 700,
    transparent: false,
    decorations: true,
    alwaysOnTop: false,
    clickThroughCapable: false,
    obsIndependentCapture: false,
    implemented: true,
  },
  {
    label: "widget",
    role: "pomodoro_widget",
    title: "Tomato Widget",
    route: "/widget",
    width: 280,
    height: 140,
    transparent: true,
    decorations: false,
    alwaysOnTop: true,
    clickThroughCapable: true,
    obsIndependentCapture: true,
    implemented: false,
  },
];

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function getCurrentWindowLabel(): string {
  if (!isTauriRuntime()) {
    return "main";
  }
  try {
    return getCurrentWindow().label;
  } catch {
    return "main";
  }
}

export async function fetchAppMetadata(): Promise<AppMetadata> {
  if (!isTauriRuntime()) {
    return FALLBACK_METADATA;
  }
  return invoke<AppMetadata>("get_app_metadata");
}

export async function fetchWindowBlueprints(): Promise<WindowBlueprint[]> {
  if (!isTauriRuntime()) {
    return FALLBACK_BLUEPRINTS;
  }
  return invoke<WindowBlueprint[]>("get_window_blueprints");
}

export async function fetchOpenWindows(): Promise<string[]> {
  if (!isTauriRuntime()) {
    return ["main"];
  }
  return invoke<string[]>("get_open_windows");
}
