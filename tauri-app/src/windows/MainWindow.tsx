/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { useEffect, useState } from "react";
import { BarChart3, Settings, Timer } from "lucide-react";
import {
  FloatingToolbar,
  type MainDestination,
  type ToolbarNavItem,
} from "../components/m3/FloatingToolbar";
import {
  fetchAppMetadata,
  fetchOpenWindows,
  fetchWindowBlueprints,
  type AppMetadata,
  type WindowBlueprint,
} from "../lib/tauri";
import { SettingsScreen } from "../screens/settings/SettingsScreen";
import {
  DEFAULT_SETTINGS_PREVIEW,
  type SettingsPreviewState,
  type SettingsSection,
  type ThemeMode,
} from "../screens/settings/types";
import { StatsScreen } from "../screens/stats/StatsScreen";
import { TimerScreen } from "../screens/timer/TimerScreen";
import {
  buildInitialTimerPreview,
  formatMinutes,
  SAMPLE_TOPICS,
  type TimerMode,
  type TimerPreviewState,
  type TopicPreview,
} from "../screens/timer/types";

const MAIN_DESTINATIONS: ToolbarNavItem[] = [
  { id: "timer", label: "Timer", icon: Timer },
  { id: "stats", label: "Stats", icon: BarChart3 },
  { id: "settings", label: "Settings", icon: Settings },
];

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

export function MainWindow() {
  const [activeTab, setActiveTab] = useState<MainDestination>("timer");
  const [settingsSection, setSettingsSection] =
    useState<SettingsSection | null>("timer");
  const [settings, setSettings] = useState<SettingsPreviewState>(
    DEFAULT_SETTINGS_PREVIEW
  );
  const [themeMode, setThemeMode] = useState<ThemeMode>(() => {
    if (typeof window === "undefined") return "light";
    return window.matchMedia?.("(prefers-color-scheme: dark)").matches
      ? "dark"
      : "light";
  });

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

  useEffect(() => {
    const root = document.documentElement;
    root.classList.toggle("dark", themeMode === "dark" || themeMode === "amoled");
    root.classList.toggle("amoled", themeMode === "amoled");
  }, [themeMode]);

  useEffect(() => {
    let active = true;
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
        // Fallback already handled inside lib/tauri.ts for non-Tauri environments
      });
    return () => {
      active = false;
    };
  }, []);

  const handleTogglePlay = () => {
    setResetSnackbarVisible(false);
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
  };

  const handleReset = () => {
    setPreviousStateForUndo(timerState);
    setTimerState(buildInitialTimerPreview(currentTopic));
    setResetSnackbarVisible(true);
  };

  const handleUndoReset = () => {
    if (previousStateForUndo) {
      setTimerState(previousStateForUndo);
    }
    setResetSnackbarVisible(false);
  };

  const handleSkip = () => {
    setResetSnackbarVisible(false);
    setTimerState((prev) => advanceVisualPreview(prev, currentTopic));
  };

  const handleSelectTopic = (topic: TopicPreview) => {
    setCurrentTopic(topic);
    setTimerState(buildInitialTimerPreview(topic));
    setResetSnackbarVisible(false);
  };

  const handleOpenTopicSettings = () => {
    setActiveTab("settings");
    setSettingsSection("topics");
  };

  const handleAddTopic = (name: string) => {
    const created: TopicPreview = {
      id: `custom-${Date.now()}`,
      name,
      focusMinutes: settings.focusMinutes,
      shortBreakMinutes: settings.shortBreakMinutes,
      longBreakMinutes: settings.longBreakMinutes,
      sessionsBeforeLongBreak: settings.sessionsBeforeLongBreak,
    };
    setTopics((prev) => [...prev, created]);
  };

  const handleDeleteTopic = (id: string) => {
    setTopics((prev) => prev.filter((t) => t.id !== id));
    if (currentTopic.id === id) {
      setCurrentTopic(SAMPLE_TOPICS[0]);
      setTimerState(buildInitialTimerPreview(SAMPLE_TOPICS[0]));
    }
  };

  const handleResetAllPreviewSettings = () => {
    setSettings(DEFAULT_SETTINGS_PREVIEW);
    setTopics(SAMPLE_TOPICS);
    setCurrentTopic(SAMPLE_TOPICS[0]);
    setTimerState(buildInitialTimerPreview(SAMPLE_TOPICS[0]));
  };

  return (
    <div className="relative flex h-full w-full flex-col bg-md-surface text-md-on-surface transition-colors duration-200">
      <div className="min-h-0 flex-1 overflow-hidden">
        {activeTab === "timer" && (
          <TimerScreen
            timerState={timerState}
            topics={topics}
            currentTopic={currentTopic}
            brandName={metadata?.name ?? "Tomato"}
            onTogglePlay={handleTogglePlay}
            onReset={handleReset}
            onUndoReset={handleUndoReset}
            onSkip={handleSkip}
            onSelectTopic={handleSelectTopic}
            onOpenTopicSettings={handleOpenTopicSettings}
            snackbarVisible={resetSnackbarVisible}
            onDismissSnackbar={() => setResetSnackbarVisible(false)}
          />
        )}

        {activeTab === "stats" && <StatsScreen />}

        {activeTab === "settings" && (
          <SettingsScreen
            selectedSection={settingsSection}
            onSelectSection={setSettingsSection}
            settings={settings}
            onUpdateSettings={(patch) =>
              setSettings((prev) => ({ ...prev, ...patch }))
            }
            onResetAllPreviewSettings={handleResetAllPreviewSettings}
            themeMode={themeMode}
            onChangeTheme={setThemeMode}
            topics={topics}
            currentTopicId={currentTopic.id}
            onAddTopic={handleAddTopic}
            onDeleteTopic={handleDeleteTopic}
            metadata={metadata}
            blueprints={blueprints}
            openWindows={openWindows}
          />
        )}
      </div>

      <FloatingToolbar
        items={MAIN_DESTINATIONS}
        active={activeTab}
        onSelect={setActiveTab}
        tone={timerState.mode === "focus" ? "focus" : "break"}
      />
    </div>
  );
}
