/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { useState } from "react";
import { ListDetailLayout } from "../../components/m3/AdaptivePanes";
import { useTranslation } from "../../i18n/I18nContext";
import type {
  AppMetadata,
  AudioStatus,
  WindowBlueprint,
} from "../../lib/tauri";
import type { TopicPreview } from "../timer/types";
import { SettingsDetailPane } from "./SettingsDetailPane";
import { SettingsMainPane } from "./SettingsMainPane";
import type {
  SettingsPreviewState,
  SettingsSection,
  ThemeMode,
} from "./types";

interface SettingsScreenProps {
  selectedSection: SettingsSection | null;
  onSelectSection: (section: SettingsSection | null) => void;
  settings: SettingsPreviewState;
  onUpdateSettings: (patch: Partial<SettingsPreviewState>) => void;
  onResetAllPreviewSettings: () => void;
  themeMode: ThemeMode;
  onChangeTheme: (mode: ThemeMode) => void;
  topics: TopicPreview[];
  currentTopicId: string;
  onAddTopic: (name: string) => void;
  onDeleteTopic: (id: string) => void;
  metadata: AppMetadata | null;
  blueprints: WindowBlueprint[];
  openWindows: string[];
  audioStatus?: AudioStatus;
  onPreviewAlarm?: (soundLabel?: string, volume?: number) => void;
  errorMessage?: string | null;
}

export function SettingsScreen({
  selectedSection,
  onSelectSection,
  settings,
  onUpdateSettings,
  onResetAllPreviewSettings,
  themeMode,
  onChangeTheme,
  topics,
  currentTopicId,
  onAddTopic,
  onDeleteTopic,
  metadata,
  blueprints,
  openWindows,
  audioStatus,
  onPreviewAlarm,
  errorMessage,
}: SettingsScreenProps) {
  const { t } = useTranslation();
  const [confirmResetOpen, setConfirmResetOpen] = useState(false);

  return (
    <div className="relative h-full w-full">
      <ListDetailLayout
        hasActiveDetail={selectedSection !== null}
        list={
          <SettingsMainPane
            selected={selectedSection}
            onSelect={(sec) => onSelectSection(sec)}
            metadata={metadata}
            onAskResetData={() => setConfirmResetOpen(true)}
          />
        }
        detail={
          <SettingsDetailPane
            section={selectedSection}
            onBack={() => onSelectSection(null)}
            settings={settings}
            onUpdateSettings={onUpdateSettings}
            themeMode={themeMode}
            onChangeTheme={onChangeTheme}
            topics={topics}
            currentTopicId={currentTopicId}
            onAddTopic={onAddTopic}
            onDeleteTopic={onDeleteTopic}
            metadata={metadata}
            blueprints={blueprints}
            openWindows={openWindows}
            audioStatus={audioStatus}
            onPreviewAlarm={onPreviewAlarm}
            errorMessage={errorMessage}
          />
        }
      />

      {/* Material 3 Confirmation Dialog for Reset Data */}
      {confirmResetOpen && (
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="reset-dialog-title"
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
        >
          <div className="w-full max-w-sm rounded-[28px] bg-md-surface-container-high p-6 shadow-2xl">
            <h3
              id="reset-dialog-title"
              className="font-tomato-topbar text-xl text-md-on-surface"
            >
              {t("settings.reset_dialog.title")}
            </h3>
            <p className="font-tomato-regular mt-2 text-sm text-md-on-surface-variant">
              {t("settings.reset_dialog.body")}
            </p>
            <div className="mt-6 flex justify-end gap-2">
              <button
                type="button"
                onClick={() => setConfirmResetOpen(false)}
                className="font-tomato-expressive cursor-pointer rounded-full px-4 py-2 text-sm text-md-primary hover:bg-md-primary/10"
              >
                {t("settings.reset_dialog.cancel")}
              </button>
              <button
                type="button"
                onClick={() => {
                  onResetAllPreviewSettings();
                  setConfirmResetOpen(false);
                }}
                className="font-tomato-expressive cursor-pointer rounded-full bg-md-error px-4 py-2 text-sm text-md-on-error hover:opacity-90"
              >
                {t("settings.reset_dialog.confirm")}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
