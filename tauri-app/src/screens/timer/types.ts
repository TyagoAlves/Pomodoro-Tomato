/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

export type TimerMode = "focus" | "short_break" | "long_break";

export interface TopicPreview {
  id: string;
  name: string;
  focusMinutes: number;
  shortBreakMinutes: number;
  longBreakMinutes: number;
  sessionsBeforeLongBreak: number;
}

export interface TimerPreviewState {
  mode: TimerMode;
  running: boolean;
  alarmRinging?: boolean;
  canUndoReset?: boolean;
  lastPersistenceError?: string | null;
  showBrandTitle: boolean;
  currentFocusCount: number;
  totalFocusCount: number;
  progress: number; // 0..1
  timeStr: string;
  nextMode: TimerMode;
  nextTimeStr: string;
}

export const SAMPLE_TOPICS: TopicPreview[] = [
  {
    id: "default",
    name: "Default",
    focusMinutes: 25,
    shortBreakMinutes: 5,
    longBreakMinutes: 15,
    sessionsBeforeLongBreak: 4,
  },
  {
    id: "coding",
    name: "Coding",
    focusMinutes: 50,
    shortBreakMinutes: 10,
    longBreakMinutes: 20,
    sessionsBeforeLongBreak: 4,
  },
  {
    id: "study",
    name: "Study",
    focusMinutes: 30,
    shortBreakMinutes: 5,
    longBreakMinutes: 15,
    sessionsBeforeLongBreak: 4,
  },
  {
    id: "reading",
    name: "Reading",
    focusMinutes: 20,
    shortBreakMinutes: 5,
    longBreakMinutes: 15,
    sessionsBeforeLongBreak: 4,
  },
];

export function formatMinutes(minutes: number): string {
  return `${String(minutes).padStart(2, "0")}:00`;
}

export function formatRemainingMs(remainingMs: number): string {
  const totalSeconds = Math.max(0, Math.ceil(remainingMs / 1000));
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;
  if (hours > 0) {
    return `${hours}:${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`;
  }
  return `${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`;
}

export function buildInitialTimerPreview(
  topic: TopicPreview
): TimerPreviewState {
  return {
    mode: "focus",
    running: false,
    showBrandTitle: true,
    currentFocusCount: 1,
    totalFocusCount: topic.sessionsBeforeLongBreak,
    progress: 0,
    timeStr: formatMinutes(topic.focusMinutes),
    nextMode: "short_break",
    nextTimeStr: formatMinutes(topic.shortBreakMinutes),
  };
}
