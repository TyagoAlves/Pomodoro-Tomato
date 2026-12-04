/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

export type ThemeMode = "light" | "dark" | "amoled";

export type SettingsSection =
  | "timer"
  | "topics"
  | "alarm"
  | "appearance"
  | "backup"
  | "about"
  | "advanced";

export interface SettingsPreviewState {
  focusMinutes: number;
  shortBreakMinutes: number;
  longBreakMinutes: number;
  sessionsBeforeLongBreak: number;
  autostartNextSession: boolean;
  alwaysOnDisplay: boolean;
  doNotDisturb: boolean;
  alarmEnabled: boolean;
  alarmSound: string;
  alarmVolume: number;
  useMediaVolume: boolean;
  vibrateEnabled: boolean;
  customWindowDecor: boolean;
}

export const DEFAULT_SETTINGS_PREVIEW: SettingsPreviewState = {
  focusMinutes: 25,
  shortBreakMinutes: 5,
  longBreakMinutes: 15,
  sessionsBeforeLongBreak: 4,
  autostartNextSession: false,
  alwaysOnDisplay: false,
  doNotDisturb: false,
  alarmEnabled: true,
  alarmSound: "Soft Chime",
  alarmVolume: 80,
  useMediaVolume: false,
  vibrateEnabled: true,
  customWindowDecor: true,
};

export const ALARM_SOUNDS = [
  "Soft Chime",
  "Marimba",
  "Classic Bell",
  "Digital Pulse",
];
