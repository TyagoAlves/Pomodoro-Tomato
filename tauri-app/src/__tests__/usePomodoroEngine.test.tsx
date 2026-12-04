/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { usePomodoroEngine } from "../hooks/usePomodoroEngine";
import {
  alarmSoundIdToLabel,
  alarmSoundLabelToId,
  PREF_ALARM_SOUND,
  type BackendTimerSnapshot,
  type TopicRecord,
} from "../lib/tauri";
import { formatRemainingMs } from "../screens/timer/types";

const invokeMock = vi.fn();
let timerStateListener: ((event: { payload: BackendTimerSnapshot }) => void) | null =
  null;
const unlistenMock = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(
    async (
      _eventName: string,
      cb: (event: { payload: BackendTimerSnapshot }) => void
    ) => {
      timerStateListener = cb;
      return unlistenMock;
    }
  ),
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({ label: "main" }),
}));

const BASE_TOPICS: TopicRecord[] = [
  {
    id: 1,
    name: "Default",
    colorHex: "#4C662B",
    shape: "COOKIE_7_SIDED",
    focusTimeMs: 25 * 60_000,
    shortBreakTimeMs: 5 * 60_000,
    longBreakTimeMs: 15 * 60_000,
    sessionLength: 4,
    autostartNextSession: false,
    dndEnabled: false,
  },
];

const INITIAL_SNAPSHOT: BackendTimerSnapshot = {
  revision: "10",
  mode: "focus",
  status: "idle",
  remainingMs: 25 * 60_000,
  totalMs: 25 * 60_000,
  progress: 0,
  currentFocusCount: 1,
  totalFocusCount: 4,
  topicId: 1,
  topicName: "Default",
  showBrandTitle: true,
  alarmRinging: false,
  canUndoReset: false,
  recoveryFailed: false,
  lastPersistenceError: null,
};

describe("S3.6 Tauri IPC Bridge & usePomodoroEngine", () => {
  beforeEach(() => {
    invokeMock.mockReset();
    unlistenMock.mockReset();
    timerStateListener = null;
  });

  afterEach(() => {
    delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
  });

  it("maps alarm sound labels to backend snake_case preset IDs and preserves custom file paths", () => {
    expect(alarmSoundLabelToId("Soft Chime")).toBe("soft_chime");
    expect(alarmSoundLabelToId("Marimba")).toBe("marimba");
    expect(alarmSoundLabelToId("Classic Bell")).toBe("classic_bell");
    expect(alarmSoundLabelToId("Digital Pulse")).toBe("digital_pulse");
    expect(alarmSoundLabelToId("C:\\sounds\\bell.wav")).toBe(
      "C:\\sounds\\bell.wav"
    );

    expect(alarmSoundIdToLabel("soft_chime")).toBe("Soft Chime");
    expect(alarmSoundIdToLabel("marimba")).toBe("Marimba");
    expect(alarmSoundIdToLabel("classic_bell")).toBe("Classic Bell");
    expect(alarmSoundIdToLabel("digital_pulse")).toBe("Digital Pulse");
    expect(alarmSoundIdToLabel("/tmp/custom.ogg")).toBe("/tmp/custom.ogg");
  });

  it("formats remaining milliseconds consistently with ceiling seconds", () => {
    expect(formatRemainingMs(1_500_000)).toBe("25:00");
    expect(formatRemainingMs(59_100)).toBe("01:00");
    expect(formatRemainingMs(59_000)).toBe("00:59");
    expect(formatRemainingMs(3_661_000)).toBe("1:01:01");
    expect(formatRemainingMs(0)).toBe("00:00");
  });

  it("hydrates from Tauri IPC, enforces BigInt revision ordering, and maps alarm preferences to snake_case", async () => {
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};

    invokeMock.mockImplementation(async (cmd: string) => {
      switch (cmd) {
        case "get_app_metadata":
          return {
            name: "Tomato",
            version: "0.1.0",
            license: "GPL-3.0-or-later",
            originalAuthor: "Nishant Mishra",
            migrationPhase: "S3.5",
          };
        case "get_window_blueprints":
          return [];
        case "get_open_windows":
          return ["main"];
        case "list_topics":
          return BASE_TOPICS;
        case "get_all_preferences":
          return {
            "alarm.sound": "classic_bell",
            "alarm.volume": "70",
            "appearance.theme": "dark",
          };
        case "get_timer_state":
          return INITIAL_SNAPSHOT;
        case "get_audio_status":
          return { status: "ready" };
        case "get_stats_range":
          return {
            summary: {
              startDate: "2026-12-04",
              endDate: "2026-12-04",
              topicId: null,
              focusTimeQ1Ms: 600_000,
              focusTimeQ2Ms: 0,
              focusTimeQ3Ms: 0,
              focusTimeQ4Ms: 0,
              totalFocusTimeMs: 600_000,
              breakTimeMs: 120_000,
              activeDays: 1,
            },
            daily: [],
          };
        case "toggle_timer":
          return {
            ...INITIAL_SNAPSHOT,
            revision: "11",
            status: "running",
            showBrandTitle: false,
          };
        case "stop_alarm":
          return {
            ...INITIAL_SNAPSHOT,
            revision: "13",
            status: "idle",
            alarmRinging: false,
          };
        case "set_preference":
        case "preview_alarm":
          return null;
        default:
          return null;
      }
    });

    const { result, unmount } = renderHook(() => usePomodoroEngine());

    await waitFor(() => {
      expect(result.current.settings.alarmSound).toBe("Classic Bell");
      expect(result.current.settings.alarmVolume).toBe(70);
      expect(result.current.themeMode).toBe("dark");
      expect(result.current.timerState.timeStr).toBe("25:00");
    });

    // Stale event (revision 9 < 10) MUST be ignored
    act(() => {
      timerStateListener?.({
        payload: {
          ...INITIAL_SNAPSHOT,
          revision: "9",
          remainingMs: 1_000,
        },
      });
    });
    expect(result.current.timerState.timeStr).toBe("25:00");

    // Newer event (revision 12 > 10) MUST update clock and alarmRinging
    act(() => {
      timerStateListener?.({
        payload: {
          ...INITIAL_SNAPSHOT,
          revision: "12",
          status: "alarm_ringing",
          remainingMs: 0,
          alarmRinging: true,
        },
      });
    });
    expect(result.current.timerState.timeStr).toBe("00:00");
    expect(result.current.timerState.alarmRinging).toBe(true);

    // Selecting "Marimba" must persist snake_case "marimba" via set_preference
    act(() => {
      result.current.handleUpdateSettings({ alarmSound: "Marimba" });
    });
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("set_preference", {
        key: PREF_ALARM_SOUND,
        value: "marimba",
      });
    });

    // Preview alarm must pass snake_case "marimba"
    act(() => {
      result.current.handlePreviewAlarm("Marimba", 70);
    });
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("preview_alarm", {
        sound: "marimba",
        volume: 70,
      });
    });

    // Stop alarm invokes stop_alarm IPC
    act(() => {
      result.current.handleStopAlarm();
    });
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("stop_alarm");
      expect(result.current.timerState.alarmRinging).toBe(false);
    });

    unmount();
    expect(unlistenMock).toHaveBeenCalled();
  });
});
