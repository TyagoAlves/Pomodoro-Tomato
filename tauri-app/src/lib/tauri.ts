/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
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

export type BackendTimerMode = "focus" | "short_break" | "long_break";
export type BackendTimerStatus = "idle" | "running" | "paused" | "alarm_ringing";

export interface BackendTimerSnapshot {
  revision: string;
  mode: BackendTimerMode;
  status: BackendTimerStatus;
  remainingMs: number;
  totalMs: number;
  progress: number;
  currentFocusCount: number;
  totalFocusCount: number;
  topicId: number;
  topicName: string;
  showBrandTitle: boolean;
  alarmRinging: boolean;
  canUndoReset: boolean;
  recoveryFailed: boolean;
  lastPersistenceError: string | null;
}

export interface TopicTimerConfig {
  id: number;
  name: string;
  focusTimeMs: number;
  shortBreakTimeMs: number;
  longBreakTimeMs: number;
  sessionLength: number;
  autostartNextSession: boolean;
}

export interface TopicRecord {
  id: number;
  name: string;
  colorHex: string;
  shape: string;
  focusTimeMs: number;
  shortBreakTimeMs: number;
  longBreakTimeMs: number;
  sessionLength: number;
  autostartNextSession: boolean;
  dndEnabled: boolean;
}

export interface TopicUpsertInput {
  name: string;
  colorHex: string;
  shape: string;
  focusTimeMs: number;
  shortBreakTimeMs: number;
  longBreakTimeMs: number;
  sessionLength: number;
  autostartNextSession: boolean;
  dndEnabled: boolean;
}

export type BackendStatsPeriod = "day" | "week" | "month" | "year";

export interface DailyStatAggregate {
  date: string;
  focusTimeQ1Ms: number;
  focusTimeQ2Ms: number;
  focusTimeQ3Ms: number;
  focusTimeQ4Ms: number;
  totalFocusTimeMs: number;
  breakTimeMs: number;
}

export interface StatsSummary {
  startDate: string;
  endDate: string;
  topicId: number | null;
  focusTimeQ1Ms: number;
  focusTimeQ2Ms: number;
  focusTimeQ3Ms: number;
  focusTimeQ4Ms: number;
  totalFocusTimeMs: number;
  breakTimeMs: number;
  activeDays: number;
}

export interface StatsRangeResult {
  summary: StatsSummary;
  daily: DailyStatAggregate[];
}

export type AudioStatus =
  | { status: "ready" }
  | { status: "unavailable"; reason: string };

export type WidgetSizePreset = "small" | "medium" | "large" | "custom";
export type WidgetPositionPreset =
  | "top_right"
  | "top_left"
  | "bottom_right"
  | "bottom_left"
  | "custom";
export type WidgetMode = "edit" | "presentation";

export interface WidgetSettingsRecord {
  x: number | null;
  y: number | null;
  monitorId: string | null;
  width: number;
  height: number;
  sizePreset: WidgetSizePreset;
  positionPreset: WidgetPositionPreset;
  alwaysOnTop: boolean;
  clickThrough: boolean;
  mode: WidgetMode;
  visible: boolean;
}

export interface MonitorInfo {
  id: string;
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  scaleFactor: number;
  isPrimary: boolean;
}

export const DEFAULT_WIDGET_SETTINGS: WidgetSettingsRecord = {
  x: null,
  y: null,
  monitorId: null,
  width: 280,
  height: 140,
  sizePreset: "medium",
  positionPreset: "top_right",
  alwaysOnTop: true,
  clickThrough: false,
  mode: "edit",
  visible: false,
};

export const TIMER_STATE_EVENT = "timer:state";
export const PREFERENCES_UPDATED_EVENT = "preferences:updated";
export const WIDGET_SETTINGS_UPDATED_EVENT = "widget:settings-updated";

export interface PreferenceUpdatedPayload {
  key: string;
  value: string;
}

export const PREF_ALARM_ENABLED = "alarm.enabled";
export const PREF_ALARM_VOLUME = "alarm.volume";
export const PREF_ALARM_SOUND = "alarm.sound";
export const PREF_ALARM_LOOP = "alarm.loop";
export const PREF_THEME_MODE = "appearance.theme";
export const PREF_LANGUAGE = "appearance.language";
export const PREF_ALWAYS_ON_DISPLAY = "timer.always_on_display";
export const PREF_DO_NOT_DISTURB = "timer.do_not_disturb";
export const PREF_USE_MEDIA_VOLUME = "alarm.use_media_volume";
export const PREF_VIBRATE_ENABLED = "alarm.vibrate";
export const PREF_CUSTOM_WINDOW_DECOR = "advanced.custom_window_decor";

const ALARM_LABEL_TO_ID: Record<string, string> = {
  "Soft Chime": "soft_chime",
  Marimba: "marimba",
  "Classic Bell": "classic_bell",
  "Digital Pulse": "digital_pulse",
};

const ALARM_ID_TO_LABEL: Record<string, string> = {
  soft_chime: "Soft Chime",
  marimba: "Marimba",
  classic_bell: "Classic Bell",
  digital_pulse: "Digital Pulse",
};

/** Maps human-readable S2.4 alarm labels to backend snake_case preset IDs, preserving file paths. */
export function alarmSoundLabelToId(labelOrPath: string): string {
  const trimmed = labelOrPath.trim();
  return ALARM_LABEL_TO_ID[trimmed] ?? trimmed;
}

/** Maps backend snake_case preset IDs back to human-readable labels, preserving file paths. */
export function alarmSoundIdToLabel(idOrPath: string): string {
  const trimmed = idOrPath.trim();
  return ALARM_ID_TO_LABEL[trimmed] ?? trimmed;
}

const FALLBACK_METADATA: AppMetadata = {
  name: "Tomato",
  version: "0.1.0",
  license: "GPL-3.0-or-later",
  originalAuthor: "Nishant Mishra",
  migrationPhase: "S3.6",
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

// --- Authoritative Pomodoro Engine IPC ---

export async function invokeGetTimerState(): Promise<BackendTimerSnapshot> {
  return invoke<BackendTimerSnapshot>("get_timer_state");
}

export async function invokeToggleTimer(): Promise<BackendTimerSnapshot> {
  return invoke<BackendTimerSnapshot>("toggle_timer");
}

export async function invokeResetTimer(): Promise<BackendTimerSnapshot> {
  return invoke<BackendTimerSnapshot>("reset_timer");
}

export async function invokeUndoReset(): Promise<BackendTimerSnapshot> {
  return invoke<BackendTimerSnapshot>("undo_reset");
}

export async function invokeSkipTimer(): Promise<BackendTimerSnapshot> {
  return invoke<BackendTimerSnapshot>("skip_timer");
}

export async function invokeStopAlarm(): Promise<BackendTimerSnapshot> {
  return invoke<BackendTimerSnapshot>("stop_alarm");
}

export async function invokeSetActiveTopic(
  topic: TopicTimerConfig
): Promise<BackendTimerSnapshot> {
  return invoke<BackendTimerSnapshot>("set_active_topic", { topic });
}

export async function listenTimerState(
  onSnapshot: (snapshot: BackendTimerSnapshot) => void
): Promise<() => void> {
  return listen<BackendTimerSnapshot>(TIMER_STATE_EVENT, (event) => {
    onSnapshot(event.payload);
  });
}

export async function listenPreferencesUpdated(
  onUpdate: (payload: PreferenceUpdatedPayload) => void
): Promise<() => void> {
  return listen<PreferenceUpdatedPayload>(PREFERENCES_UPDATED_EVENT, (event) => {
    onUpdate(event.payload);
  });
}

// --- Domain Repository IPC (Topics, Preferences, Statistics) ---

export async function invokeListTopics(): Promise<TopicRecord[]> {
  return invoke<TopicRecord[]>("list_topics");
}

export async function invokeCreateTopic(
  input: TopicUpsertInput
): Promise<TopicRecord> {
  return invoke<TopicRecord>("create_topic", { input });
}

export async function invokeUpdateTopic(
  id: number,
  input: TopicUpsertInput
): Promise<TopicRecord> {
  return invoke<TopicRecord>("update_topic", { id, input });
}

export async function invokeDeleteTopic(topicId: number): Promise<void> {
  return invoke<void>("delete_topic", { topicId });
}

export async function invokeGetAllPreferences(): Promise<
  Record<string, string>
> {
  return invoke<Record<string, string>>("get_all_preferences");
}

export async function invokeSetPreference(
  key: string,
  value: string
): Promise<void> {
  return invoke<void>("set_preference", { key, value });
}

export async function invokeGetStatsSummary(
  period: BackendStatsPeriod,
  topicId?: number | null
): Promise<StatsSummary> {
  return invoke<StatsSummary>("get_stats_summary", {
    period,
    topicId: topicId ?? null,
  });
}

export async function invokeGetStatsRange(
  startDate: string,
  endDate: string,
  topicId?: number | null
): Promise<StatsRangeResult> {
  return invoke<StatsRangeResult>("get_stats_range", {
    startDate,
    endDate,
    topicId: topicId ?? null,
  });
}

// --- Native Audio IPC ---

export async function invokeGetAudioStatus(): Promise<AudioStatus> {
  return invoke<AudioStatus>("get_audio_status");
}

export async function invokePreviewAlarm(
  sound?: string,
  volume?: number
): Promise<void> {
  return invoke<void>("preview_alarm", {
    sound: sound ? alarmSoundLabelToId(sound) : null,
    volume: volume ?? null,
  });
}

export async function invokeStopAlarmPreview(): Promise<void> {
  return invoke<void>("stop_alarm_preview");
}

// --- Floating Transparent Widget IPC (S4.2) ---

export async function invokeListMonitors(): Promise<MonitorInfo[]> {
  if (!isTauriRuntime()) {
    return [
      {
        id: "monitor-0",
        name: "Primary Monitor",
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
        scaleFactor: 1,
        isPrimary: true,
      },
    ];
  }
  return invoke<MonitorInfo[]>("list_monitors");
}

export async function invokeGetWidgetSettings(): Promise<WidgetSettingsRecord> {
  if (!isTauriRuntime()) {
    return DEFAULT_WIDGET_SETTINGS;
  }
  return invoke<WidgetSettingsRecord>("get_widget_settings");
}

export async function invokeUpdateWidgetSettings(
  settings: WidgetSettingsRecord
): Promise<WidgetSettingsRecord> {
  if (!isTauriRuntime()) {
    return settings;
  }
  return invoke<WidgetSettingsRecord>("update_widget_settings", { settings });
}

export async function invokeOpenWidget(): Promise<WidgetSettingsRecord> {
  if (!isTauriRuntime()) {
    return { ...DEFAULT_WIDGET_SETTINGS, visible: true };
  }
  return invoke<WidgetSettingsRecord>("open_widget");
}

export async function invokeCloseWidget(): Promise<WidgetSettingsRecord> {
  if (!isTauriRuntime()) {
    return { ...DEFAULT_WIDGET_SETTINGS, visible: false };
  }
  return invoke<WidgetSettingsRecord>("close_widget");
}

export async function invokeResetWidgetPosition(): Promise<WidgetSettingsRecord> {
  if (!isTauriRuntime()) {
    return DEFAULT_WIDGET_SETTINGS;
  }
  return invoke<WidgetSettingsRecord>("reset_widget_position");
}

export async function listenWidgetSettingsUpdated(
  onUpdate: (settings: WidgetSettingsRecord) => void
): Promise<() => void> {
  return listen<WidgetSettingsRecord>(WIDGET_SETTINGS_UPDATED_EVENT, (event) => {
    onUpdate(event.payload);
  });
}
