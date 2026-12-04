/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { useCallback, useEffect, useRef, useState } from "react";
import {
  alarmSoundIdToLabel,
  alarmSoundLabelToId,
  fetchAppMetadata,
  fetchOpenWindows,
  fetchWindowBlueprints,
  invokeCreateTopic,
  invokeDeleteTopic,
  invokeGetAllPreferences,
  invokeGetAudioStatus,
  invokeGetStatsRange,
  invokeGetTimerState,
  invokeListTopics,
  invokePreviewAlarm,
  invokeResetTimer,
  invokeSetActiveTopic,
  invokeSetPreference,
  invokeSkipTimer,
  invokeStopAlarm,
  invokeToggleTimer,
  invokeUndoReset,
  invokeUpdateTopic,
  isTauriRuntime,
  listenTimerState,
  PREF_ALARM_ENABLED,
  PREF_ALARM_SOUND,
  PREF_ALARM_VOLUME,
  PREF_ALWAYS_ON_DISPLAY,
  PREF_CUSTOM_WINDOW_DECOR,
  PREF_DO_NOT_DISTURB,
  PREF_THEME_MODE,
  PREF_USE_MEDIA_VOLUME,
  PREF_VIBRATE_ENABLED,
  type AppMetadata,
  type AudioStatus,
  type BackendTimerSnapshot,
  type StatsRangeResult,
  type TopicRecord,
  type TopicUpsertInput,
  type WindowBlueprint,
} from "../lib/tauri";
import {
  DEFAULT_SETTINGS_PREVIEW,
  type SettingsPreviewState,
  type ThemeMode,
} from "../screens/settings/types";
import {
  buildInitialTimerPreview,
  formatMinutes,
  formatRemainingMs,
  SAMPLE_TOPICS,
  type TimerMode,
  type TimerPreviewState,
  type TopicPreview,
} from "../screens/timer/types";

export interface LiveStatsBundle {
  today: StatsRangeResult | null;
  lastWeek: StatsRangeResult | null;
  lastMonth: StatsRangeResult | null;
  lastYear: StatsRangeResult | null;
}

function toIsoLocalDate(d: Date): string {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

function daysAgo(days: number): Date {
  const d = new Date();
  d.setDate(d.getDate() - days);
  return d;
}

function topicRecordToPreview(rec: TopicRecord): TopicPreview {
  return {
    id: String(rec.id),
    name: rec.name,
    focusMinutes: Math.max(1, Math.round(rec.focusTimeMs / 60_000)),
    shortBreakMinutes: Math.max(1, Math.round(rec.shortBreakTimeMs / 60_000)),
    longBreakMinutes: Math.max(1, Math.round(rec.longBreakTimeMs / 60_000)),
    sessionsBeforeLongBreak: Math.max(1, rec.sessionLength),
  };
}

function computeNextPreview(
  mode: TimerMode,
  currentFocusCount: number,
  totalFocusCount: number,
  topic: TopicPreview
): { nextMode: TimerMode; nextTimeStr: string } {
  if (mode === "focus") {
    const isLast = currentFocusCount >= totalFocusCount;
    const nextMode: TimerMode = isLast ? "long_break" : "short_break";
    const mins = isLast ? topic.longBreakMinutes : topic.shortBreakMinutes;
    return { nextMode, nextTimeStr: formatMinutes(mins) };
  }
  return {
    nextMode: "focus",
    nextTimeStr: formatMinutes(topic.focusMinutes),
  };
}

function snapshotToPreviewState(
  snap: BackendTimerSnapshot,
  topic: TopicPreview
): TimerPreviewState {
  const { nextMode, nextTimeStr } = computeNextPreview(
    snap.mode,
    snap.currentFocusCount,
    snap.totalFocusCount,
    topic
  );
  return {
    mode: snap.mode,
    running: snap.status === "running",
    alarmRinging: snap.alarmRinging,
    canUndoReset: snap.canUndoReset,
    lastPersistenceError: snap.lastPersistenceError,
    showBrandTitle: snap.showBrandTitle,
    currentFocusCount: snap.currentFocusCount,
    totalFocusCount: snap.totalFocusCount,
    progress: snap.progress,
    timeStr: formatRemainingMs(snap.remainingMs),
    nextMode,
    nextTimeStr,
  };
}

function parseBoolPref(raw: string | undefined, fallback: boolean): boolean {
  if (raw === undefined) return fallback;
  const v = raw.trim().toLowerCase();
  if (v === "true" || v === "1") return true;
  if (v === "false" || v === "0") return false;
  return fallback;
}

function parseNumberPref(
  raw: string | undefined,
  fallback: number,
  min: number,
  max: number
): number {
  if (raw === undefined) return fallback;
  const parsed = Number(raw);
  if (!Number.isFinite(parsed)) return fallback;
  return Math.min(max, Math.max(min, Math.round(parsed)));
}

function advanceVisualPreview(
  prev: TimerPreviewState,
  topic: TopicPreview
): TimerPreviewState {
  const total = topic.sessionsBeforeLongBreak;

  if (prev.mode === "focus") {
    const isLast = prev.currentFocusCount >= total;
    const nextMode: TimerMode = isLast ? "long_break" : "short_break";
    const breakMins = isLast ? topic.longBreakMinutes : topic.shortBreakMinutes;
    return {
      ...prev,
      mode: nextMode,
      showBrandTitle: false,
      progress: prev.running ? 0.35 : 0.28,
      timeStr: formatMinutes(breakMins),
      nextMode: "focus",
      nextTimeStr: formatMinutes(topic.focusMinutes),
    };
  }

  const nextFocusCount =
    prev.mode === "long_break" ? 1 : prev.currentFocusCount + 1;
  const upcomingBreakMode: TimerMode =
    nextFocusCount >= total ? "long_break" : "short_break";
  const upcomingBreakMins =
    upcomingBreakMode === "long_break"
      ? topic.longBreakMinutes
      : topic.shortBreakMinutes;

  return {
    ...prev,
    mode: "focus",
    showBrandTitle: false,
    currentFocusCount: nextFocusCount,
    totalFocusCount: total,
    progress: prev.running ? 0.22 : 0,
    timeStr: formatMinutes(topic.focusMinutes),
    nextMode: upcomingBreakMode,
    nextTimeStr: formatMinutes(upcomingBreakMins),
  };
}

export function usePomodoroEngine() {
  const [settings, setSettings] = useState<SettingsPreviewState>(
    DEFAULT_SETTINGS_PREVIEW
  );
  const [themeMode, setThemeMode] = useState<ThemeMode>(() => {
    if (typeof window === "undefined") return "light";
    return window.matchMedia?.("(prefers-color-scheme: dark)").matches
      ? "dark"
      : "light";
  });

  const [topicRecords, setTopicRecords] = useState<TopicRecord[]>([]);
  const [topics, setTopics] = useState<TopicPreview[]>(SAMPLE_TOPICS);
  const [currentTopic, setCurrentTopic] = useState<TopicPreview>(
    SAMPLE_TOPICS[0]
  );
  const [timerState, setTimerState] = useState<TimerPreviewState>(() =>
    buildInitialTimerPreview(SAMPLE_TOPICS[0])
  );
  const [previousStateForUndo, setPreviousStateForUndo] =
    useState<TimerPreviewState | null>(null);
  const [resetSnackbarVisible, setResetSnackbarVisible] = useState(false);

  const [metadata, setMetadata] = useState<AppMetadata | null>(null);
  const [blueprints, setBlueprints] = useState<WindowBlueprint[]>([]);
  const [openWindows, setOpenWindows] = useState<string[]>([]);
  const [audioStatus, setAudioStatus] = useState<AudioStatus>({
    status: "ready",
  });
  const [liveStats, setLiveStats] = useState<LiveStatsBundle | null>(null);
  const [lastError, setLastError] = useState<string | null>(null);

  const lastRevisionRef = useRef<bigint>(0n);
  const topicsRef = useRef<TopicPreview[]>(topics);
  const currentTopicRef = useRef<TopicPreview>(currentTopic);

  useEffect(() => {
    topicsRef.current = topics;
  }, [topics]);

  useEffect(() => {
    currentTopicRef.current = currentTopic;
  }, [currentTopic]);

  const applyAuthoritativeSnapshot = useCallback(
    (snap: BackendTimerSnapshot) => {
      try {
        const rev = BigInt(snap.revision);
        if (rev < lastRevisionRef.current) {
          return;
        }
        lastRevisionRef.current = rev;
      } catch {
        // Ignore malformed revision
      }

      const matchedTopic =
        topicsRef.current.find((t) => t.id === String(snap.topicId)) ??
        currentTopicRef.current;
      if (matchedTopic.id !== currentTopicRef.current.id) {
        setCurrentTopic(matchedTopic);
      }
      setTimerState(snapshotToPreviewState(snap, matchedTopic));
    },
    []
  );

  const refreshLiveStats = useCallback(async () => {
    if (!isTauriRuntime()) return;
    try {
      const todayStr = toIsoLocalDate(new Date());
      const weekStart = toIsoLocalDate(daysAgo(6));
      const monthStart = toIsoLocalDate(daysAgo(29));
      const yearStart = toIsoLocalDate(daysAgo(364));

      const [today, lastWeek, lastMonth, lastYear] = await Promise.all([
        invokeGetStatsRange(todayStr, todayStr, null),
        invokeGetStatsRange(weekStart, todayStr, null),
        invokeGetStatsRange(monthStart, todayStr, null),
        invokeGetStatsRange(yearStart, todayStr, null),
      ]);
      setLiveStats({ today, lastWeek, lastMonth, lastYear });
    } catch (err) {
      setLastError(String(err));
    }
  }, []);

  // Apply theme CSS classes
  useEffect(() => {
    const root = document.documentElement;
    root.classList.toggle(
      "dark",
      themeMode === "dark" || themeMode === "amoled"
    );
    root.classList.toggle("amoled", themeMode === "amoled");
  }, [themeMode]);

  // Initial bootstrap: metadata + Tauri engine, SQLite topics/preferences/audio + timer:state listener
  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;

    Promise.all([
      fetchAppMetadata(),
      fetchWindowBlueprints(),
      fetchOpenWindows(),
    ])
      .then(([meta, wins, open]) => {
        if (!active) return;
        setMetadata(meta);
        setBlueprints(wins);
        setOpenWindows(open);
      })
      .catch(() => {
        // Handled by fallbacks in lib/tauri.ts
      });

    if (isTauriRuntime()) {
      Promise.all([
        invokeListTopics(),
        invokeGetAllPreferences(),
        invokeGetTimerState(),
        invokeGetAudioStatus(),
      ])
        .then(([records, prefs, snap, status]) => {
          if (!active) return;
          setTopicRecords(records);
          const previews = records.map(topicRecordToPreview);
          if (previews.length > 0) {
            setTopics(previews);
            topicsRef.current = previews;
          }

          const activeTopic =
            previews.find((t) => t.id === String(snap.topicId)) ??
            previews[0] ??
            SAMPLE_TOPICS[0];
          setCurrentTopic(activeTopic);
          currentTopicRef.current = activeTopic;

          const activeRec = records.find((r) => r.id === snap.topicId);
          setSettings({
            focusMinutes: activeTopic.focusMinutes,
            shortBreakMinutes: activeTopic.shortBreakMinutes,
            longBreakMinutes: activeTopic.longBreakMinutes,
            sessionsBeforeLongBreak: activeTopic.sessionsBeforeLongBreak,
            autostartNextSession: activeRec?.autostartNextSession ?? false,
            alwaysOnDisplay: parseBoolPref(prefs[PREF_ALWAYS_ON_DISPLAY], false),
            doNotDisturb: parseBoolPref(prefs[PREF_DO_NOT_DISTURB], false),
            alarmEnabled: parseBoolPref(prefs[PREF_ALARM_ENABLED], true),
            alarmSound: alarmSoundIdToLabel(
              prefs[PREF_ALARM_SOUND] ?? "soft_chime"
            ),
            alarmVolume: parseNumberPref(prefs[PREF_ALARM_VOLUME], 80, 0, 100),
            useMediaVolume: parseBoolPref(prefs[PREF_USE_MEDIA_VOLUME], false),
            vibrateEnabled: parseBoolPref(prefs[PREF_VIBRATE_ENABLED], true),
            customWindowDecor: parseBoolPref(
              prefs[PREF_CUSTOM_WINDOW_DECOR],
              true
            ),
          });

          const savedTheme = prefs[PREF_THEME_MODE];
          if (
            savedTheme === "light" ||
            savedTheme === "dark" ||
            savedTheme === "amoled"
          ) {
            setThemeMode(savedTheme);
          }

          setAudioStatus(status);
          applyAuthoritativeSnapshot(snap);
          void refreshLiveStats();
        })
        .catch((err) => {
          if (active) setLastError(String(err));
        });

      listenTimerState((snap) => {
        if (!active) return;
        applyAuthoritativeSnapshot(snap);
      })
        .then((fn) => {
          if (!active) {
            fn();
          } else {
            unlisten = fn;
          }
        })
        .catch((err) => {
          if (active) setLastError(String(err));
        });
    }

    return () => {
      active = false;
      if (unlisten) {
        unlisten();
      }
    };
  }, [applyAuthoritativeSnapshot, refreshLiveStats]);

  const handleTogglePlay = useCallback(() => {
    setResetSnackbarVisible(false);
    setLastError(null);
    if (isTauriRuntime()) {
      void invokeToggleTimer()
        .then(applyAuthoritativeSnapshot)
        .catch((err) => setLastError(String(err)));
      return;
    }
    setTimerState((prev) => {
      const nextRunning = !prev.running;
      const nextProgress =
        nextRunning && prev.progress === 0
          ? prev.mode === "focus"
            ? 0.22
            : 0.35
          : prev.progress;
      return {
        ...prev,
        running: nextRunning,
        showBrandTitle: false,
        progress: nextProgress,
      };
    });
  }, [applyAuthoritativeSnapshot]);

  const handleReset = useCallback(() => {
    setLastError(null);
    if (isTauriRuntime()) {
      void invokeResetTimer()
        .then((snap) => {
          applyAuthoritativeSnapshot(snap);
          setResetSnackbarVisible(snap.canUndoReset);
          void refreshLiveStats();
        })
        .catch((err) => setLastError(String(err)));
      return;
    }
    setPreviousStateForUndo(timerState);
    setTimerState(buildInitialTimerPreview(currentTopic));
    setResetSnackbarVisible(true);
  }, [applyAuthoritativeSnapshot, currentTopic, refreshLiveStats, timerState]);

  const handleUndoReset = useCallback(() => {
    setResetSnackbarVisible(false);
    setLastError(null);
    if (isTauriRuntime()) {
      void invokeUndoReset()
        .then(applyAuthoritativeSnapshot)
        .catch((err) => setLastError(String(err)));
      return;
    }
    if (previousStateForUndo) {
      setTimerState(previousStateForUndo);
    }
  }, [applyAuthoritativeSnapshot, previousStateForUndo]);

  const handleSkip = useCallback(() => {
    setResetSnackbarVisible(false);
    setLastError(null);
    if (isTauriRuntime()) {
      void invokeSkipTimer()
        .then((snap) => {
          applyAuthoritativeSnapshot(snap);
          void refreshLiveStats();
        })
        .catch((err) => setLastError(String(err)));
      return;
    }
    setTimerState((prev) => advanceVisualPreview(prev, currentTopic));
  }, [applyAuthoritativeSnapshot, currentTopic, refreshLiveStats]);

  const handleStopAlarm = useCallback(() => {
    setLastError(null);
    if (isTauriRuntime()) {
      void invokeStopAlarm()
        .then((snap) => {
          applyAuthoritativeSnapshot(snap);
          void refreshLiveStats();
        })
        .catch((err) => setLastError(String(err)));
      return;
    }
    setTimerState((prev) => ({ ...prev, alarmRinging: false }));
  }, [applyAuthoritativeSnapshot, refreshLiveStats]);

  const handleSelectTopic = useCallback(
    (topic: TopicPreview) => {
      setResetSnackbarVisible(false);
      setLastError(null);
      if (isTauriRuntime()) {
        const rec = topicRecords.find((r) => String(r.id) === topic.id);
        const numericId = rec ? rec.id : Number(topic.id);
        void invokeSetActiveTopic({
          id: numericId,
          name: topic.name,
          focusTimeMs: topic.focusMinutes * 60_000,
          shortBreakTimeMs: topic.shortBreakMinutes * 60_000,
          longBreakTimeMs: topic.longBreakMinutes * 60_000,
          sessionLength: topic.sessionsBeforeLongBreak,
          autostartNextSession:
            rec?.autostartNextSession ?? settings.autostartNextSession,
        })
          .then((snap) => {
            setCurrentTopic(topic);
            setSettings((prev) => ({
              ...prev,
              focusMinutes: topic.focusMinutes,
              shortBreakMinutes: topic.shortBreakMinutes,
              longBreakMinutes: topic.longBreakMinutes,
              sessionsBeforeLongBreak: topic.sessionsBeforeLongBreak,
              autostartNextSession:
                rec?.autostartNextSession ?? prev.autostartNextSession,
            }));
            applyAuthoritativeSnapshot(snap);
          })
          .catch((err) => setLastError(String(err)));
        return;
      }
      setCurrentTopic(topic);
      setTimerState(buildInitialTimerPreview(topic));
    },
    [
      applyAuthoritativeSnapshot,
      settings.autostartNextSession,
      topicRecords,
    ]
  );

  const handleAddTopic = useCallback(
    (name: string) => {
      setLastError(null);
      if (isTauriRuntime()) {
        const input: TopicUpsertInput = {
          name,
          colorHex: "#4C662B",
          shape: "COOKIE_7_SIDED",
          focusTimeMs: settings.focusMinutes * 60_000,
          shortBreakTimeMs: settings.shortBreakMinutes * 60_000,
          longBreakTimeMs: settings.longBreakMinutes * 60_000,
          sessionLength: settings.sessionsBeforeLongBreak,
          autostartNextSession: settings.autostartNextSession,
          dndEnabled: settings.doNotDisturb,
        };
        void invokeCreateTopic(input)
          .then((created) => {
            setTopicRecords((prev) => [...prev, created]);
            setTopics((prev) => [...prev, topicRecordToPreview(created)]);
          })
          .catch((err) => setLastError(String(err)));
        return;
      }
      const created: TopicPreview = {
        id: `custom-${Date.now()}`,
        name,
        focusMinutes: settings.focusMinutes,
        shortBreakMinutes: settings.shortBreakMinutes,
        longBreakMinutes: settings.longBreakMinutes,
        sessionsBeforeLongBreak: settings.sessionsBeforeLongBreak,
      };
      setTopics((prev) => [...prev, created]);
    },
    [settings]
  );

  const handleDeleteTopic = useCallback(
    (id: string) => {
      setLastError(null);
      if (isTauriRuntime()) {
        const numericId = Number(id);
        void invokeDeleteTopic(numericId)
          .then(() => {
            setTopicRecords((prev) => prev.filter((r) => r.id !== numericId));
            setTopics((prev) => prev.filter((t) => t.id !== id));
          })
          .catch((err) => setLastError(String(err)));
        return;
      }
      setTopics((prev) => prev.filter((t) => t.id !== id));
      if (currentTopic.id === id) {
        setCurrentTopic(SAMPLE_TOPICS[0]);
        setTimerState(buildInitialTimerPreview(SAMPLE_TOPICS[0]));
      }
    },
    [currentTopic.id]
  );

  const handleUpdateSettings = useCallback(
    (patch: Partial<SettingsPreviewState>) => {
      setLastError(null);
      const next = { ...settings, ...patch };
      setSettings(next);

      if (!isTauriRuntime()) return;

      // Persist preferences using standardized backend keys
      if (patch.alarmEnabled !== undefined) {
        void invokeSetPreference(PREF_ALARM_ENABLED, String(patch.alarmEnabled))
          .catch((err) => setLastError(String(err)));
      }
      if (patch.alarmVolume !== undefined) {
        void invokeSetPreference(PREF_ALARM_VOLUME, String(patch.alarmVolume))
          .catch((err) => setLastError(String(err)));
      }
      if (patch.alarmSound !== undefined) {
        void invokeSetPreference(
          PREF_ALARM_SOUND,
          alarmSoundLabelToId(patch.alarmSound)
        ).catch((err) => setLastError(String(err)));
      }
      if (patch.useMediaVolume !== undefined) {
        void invokeSetPreference(
          PREF_USE_MEDIA_VOLUME,
          String(patch.useMediaVolume)
        ).catch((err) => setLastError(String(err)));
      }
      if (patch.vibrateEnabled !== undefined) {
        void invokeSetPreference(
          PREF_VIBRATE_ENABLED,
          String(patch.vibrateEnabled)
        ).catch((err) => setLastError(String(err)));
      }
      if (patch.alwaysOnDisplay !== undefined) {
        void invokeSetPreference(
          PREF_ALWAYS_ON_DISPLAY,
          String(patch.alwaysOnDisplay)
        ).catch((err) => setLastError(String(err)));
      }
      if (patch.doNotDisturb !== undefined) {
        void invokeSetPreference(PREF_DO_NOT_DISTURB, String(patch.doNotDisturb))
          .catch((err) => setLastError(String(err)));
      }
      if (patch.customWindowDecor !== undefined) {
        void invokeSetPreference(
          PREF_CUSTOM_WINDOW_DECOR,
          String(patch.customWindowDecor)
        ).catch((err) => setLastError(String(err)));
      }

      // If timer durations/session length/autostart changed, coordinate update on active topic
      const topicFieldChanged =
        patch.focusMinutes !== undefined ||
        patch.shortBreakMinutes !== undefined ||
        patch.longBreakMinutes !== undefined ||
        patch.sessionsBeforeLongBreak !== undefined ||
        patch.autostartNextSession !== undefined;

      if (topicFieldChanged) {
        const activeRec = topicRecords.find(
          (r) => String(r.id) === currentTopic.id
        );
        const topicId = activeRec ? activeRec.id : Number(currentTopic.id);
        if (Number.isFinite(topicId)) {
          const input: TopicUpsertInput = {
            name: activeRec?.name ?? currentTopic.name,
            colorHex: activeRec?.colorHex ?? "#4C662B",
            shape: activeRec?.shape ?? "COOKIE_7_SIDED",
            focusTimeMs: next.focusMinutes * 60_000,
            shortBreakTimeMs: next.shortBreakMinutes * 60_000,
            longBreakTimeMs: next.longBreakMinutes * 60_000,
            sessionLength: next.sessionsBeforeLongBreak,
            autostartNextSession: next.autostartNextSession,
            dndEnabled: next.doNotDisturb,
          };
          void invokeUpdateTopic(topicId, input)
            .then((updated) => {
              setTopicRecords((prev) =>
                prev.map((r) => (r.id === updated.id ? updated : r))
              );
              const preview = topicRecordToPreview(updated);
              setTopics((prev) =>
                prev.map((t) => (t.id === preview.id ? preview : t))
              );
              setCurrentTopic(preview);
            })
            .catch((err) => setLastError(String(err)));
        }
      }
    },
    [currentTopic, settings, topicRecords]
  );

  const handleChangeTheme = useCallback((mode: ThemeMode) => {
    setThemeMode(mode);
    if (isTauriRuntime()) {
      void invokeSetPreference(PREF_THEME_MODE, mode).catch((err) =>
        setLastError(String(err))
      );
    }
  }, []);

  const handlePreviewAlarm = useCallback(
    (soundLabel?: string, volume?: number) => {
      setLastError(null);
      if (!isTauriRuntime()) return;
      void invokePreviewAlarm(
        soundLabel ?? settings.alarmSound,
        volume ?? settings.alarmVolume
      ).catch((err) => setLastError(String(err)));
    },
    [settings.alarmSound, settings.alarmVolume]
  );

  const handleResetAllPreviewSettings = useCallback(() => {
    setSettings(DEFAULT_SETTINGS_PREVIEW);
    if (!isTauriRuntime()) {
      setTopics(SAMPLE_TOPICS);
      setCurrentTopic(SAMPLE_TOPICS[0]);
      setTimerState(buildInitialTimerPreview(SAMPLE_TOPICS[0]));
      return;
    }
    handleUpdateSettings(DEFAULT_SETTINGS_PREVIEW);
  }, [handleUpdateSettings]);

  return {
    settings,
    themeMode,
    topics,
    currentTopic,
    timerState,
    resetSnackbarVisible,
    setResetSnackbarVisible,
    metadata,
    blueprints,
    openWindows,
    audioStatus,
    liveStats,
    lastError,
    refreshLiveStats,
    handleTogglePlay,
    handleReset,
    handleUndoReset,
    handleSkip,
    handleStopAlarm,
    handleSelectTopic,
    handleAddTopic,
    handleDeleteTopic,
    handleUpdateSettings,
    handleChangeTheme,
    handlePreviewAlarm,
    handleResetAllPreviewSettings,
  };
}
