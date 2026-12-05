/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { useMemo, useState } from "react";
import { BarChart3, Settings, Timer } from "lucide-react";
import {
  FloatingToolbar,
  type MainDestination,
  type ToolbarNavItem,
} from "../components/m3/FloatingToolbar";
import { usePomodoroEngine } from "../hooks/usePomodoroEngine";
import { useTranslation } from "../i18n/I18nContext";
import { SettingsScreen } from "../screens/settings/SettingsScreen";
import type { SettingsSection } from "../screens/settings/types";
import { StatsScreen } from "../screens/stats/StatsScreen";
import { TimerScreen } from "../screens/timer/TimerScreen";

export function MainWindow() {
  const { t } = useTranslation();
  const [activeTab, setActiveTab] = useState<MainDestination>("timer");
  const [settingsSection, setSettingsSection] =
    useState<SettingsSection | null>("timer");

  const mainDestinations = useMemo<ToolbarNavItem[]>(
    () => [
      { id: "timer", label: t("nav.timer"), icon: Timer },
      { id: "stats", label: t("nav.stats"), icon: BarChart3 },
      { id: "settings", label: t("nav.settings"), icon: Settings },
    ],
    [t]
  );

  const {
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
  } = usePomodoroEngine();

  const handleSelectTab = (tab: MainDestination) => {
    setActiveTab(tab);
    if (tab === "stats") {
      void refreshLiveStats();
    }
  };

  const handleOpenTopicSettings = () => {
    setActiveTab("settings");
    setSettingsSection("topics");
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
            onStopAlarm={handleStopAlarm}
            onSelectTopic={handleSelectTopic}
            onOpenTopicSettings={handleOpenTopicSettings}
            snackbarVisible={resetSnackbarVisible}
            onDismissSnackbar={() => setResetSnackbarVisible(false)}
          />
        )}

        {activeTab === "stats" && <StatsScreen liveStats={liveStats} />}

        {activeTab === "settings" && (
          <SettingsScreen
            selectedSection={settingsSection}
            onSelectSection={setSettingsSection}
            settings={settings}
            onUpdateSettings={handleUpdateSettings}
            onResetAllPreviewSettings={handleResetAllPreviewSettings}
            themeMode={themeMode}
            onChangeTheme={handleChangeTheme}
            topics={topics}
            currentTopicId={currentTopic.id}
            onAddTopic={handleAddTopic}
            onDeleteTopic={handleDeleteTopic}
            metadata={metadata}
            blueprints={blueprints}
            openWindows={openWindows}
            audioStatus={audioStatus}
            onPreviewAlarm={handlePreviewAlarm}
            errorMessage={lastError}
          />
        )}
      </div>

      <FloatingToolbar
        items={mainDestinations}
        active={activeTab}
        onSelect={handleSelectTab}
      />
    </div>
  );
}
