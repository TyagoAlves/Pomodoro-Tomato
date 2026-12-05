/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import {
  Bell,
  ChevronRight,
  DatabaseBackup,
  Info,
  Palette,
  SlidersHorizontal,
  Tag,
  Timer,
} from "lucide-react";
import {
  SegmentedListGroup,
  SegmentedListItem,
} from "../../components/m3/SegmentedList";
import { useTranslation } from "../../i18n/I18nContext";
import type { AppMetadata } from "../../lib/tauri";
import type { SettingsSection } from "./types";

interface SettingsMainPaneProps {
  selected: SettingsSection | null;
  onSelect: (section: SettingsSection) => void;
  metadata: AppMetadata | null;
  onAskResetData: () => void;
}

/**
 * Faithful Material 3 Expressive SettingsMainScreen mirroring
 * shared/.../ui/settingsScreen/screens/SettingsMainScreen.kt & Navigation.kt.
 */
export function SettingsMainPane({
  selected,
  onSelect,
  metadata,
  onAskResetData,
}: SettingsMainPaneProps) {
  const { t } = useTranslation();
  const chevron = (
    <ChevronRight
      className="h-4 w-4 min-[840px]:hidden"
      aria-hidden="true"
    />
  );

  return (
    <div className="flex flex-col gap-3 px-4 pb-36 pt-5">
      <header className="pb-1">
        <h1 className="font-tomato-topbar text-center text-[32px] leading-8 text-md-on-surface">
          {t("settings.title")}
        </h1>
      </header>

      {/* Group 1: Core settingsScreens from Navigation.kt */}
      <SegmentedListGroup>
        <SegmentedListItem
          index={0}
          count={4}
          title={t("settings.section.timer")}
          supporting={t("settings.main.timer_desc")}
          leading={<Timer className="h-5 w-5" aria-hidden="true" />}
          trailing={chevron}
          selected={selected === "timer"}
          onClick={() => onSelect("timer")}
        />
        <SegmentedListItem
          index={1}
          count={4}
          title={t("settings.section.topics")}
          supporting={t("settings.main.topics_desc")}
          leading={<Tag className="h-5 w-5" aria-hidden="true" />}
          trailing={chevron}
          selected={selected === "topics"}
          onClick={() => onSelect("topics")}
        />
        <SegmentedListItem
          index={2}
          count={4}
          title={t("settings.section.alarm")}
          supporting={t("settings.main.alarm_desc")}
          leading={<Bell className="h-5 w-5" aria-hidden="true" />}
          trailing={chevron}
          selected={selected === "alarm"}
          onClick={() => onSelect("alarm")}
        />
        <SegmentedListItem
          index={3}
          count={4}
          title={t("settings.section.appearance")}
          supporting={t("settings.main.appearance_desc")}
          leading={<Palette className="h-5 w-5" aria-hidden="true" />}
          trailing={chevron}
          selected={selected === "appearance"}
          onClick={() => onSelect("appearance")}
        />
      </SegmentedListGroup>

      {/* Group 2: Backup & About */}
      <SegmentedListGroup>
        <SegmentedListItem
          index={0}
          count={2}
          title={t("settings.section.backup_full")}
          supporting={t("settings.backup.subtitle")}
          leading={<DatabaseBackup className="h-5 w-5" aria-hidden="true" />}
          trailing={chevron}
          selected={selected === "backup"}
          onClick={() => onSelect("backup")}
        />
        <SegmentedListItem
          index={1}
          count={2}
          title={t("settings.section.about")}
          supporting={`${metadata?.name ?? "Tomato"} ${metadata?.version ?? "0.1.0"} · ${metadata?.license ?? "GPL-3.0-or-later"}`}
          leading={<Info className="h-5 w-5" aria-hidden="true" />}
          trailing={chevron}
          selected={selected === "about"}
          onClick={() => onSelect("about")}
        />
      </SegmentedListGroup>

      {/* Group 3: Platform / Advanced (preserves S1 multi-window diagnostics) */}
      <SegmentedListGroup>
        <SegmentedListItem
          index={0}
          count={1}
          title={t("settings.section.advanced")}
          supporting={t("settings.advanced.subtitle")}
          leading={<SlidersHorizontal className="h-5 w-5" aria-hidden="true" />}
          trailing={chevron}
          selected={selected === "advanced"}
          onClick={() => onSelect("advanced")}
        />
      </SegmentedListGroup>

      {/* Reset data button (mirrors SettingsMainScreen.kt bottom TextButton) */}
      <div className="flex justify-center pt-2">
        <button
          type="button"
          onClick={onAskResetData}
          className="font-tomato-expressive cursor-pointer rounded-full px-5 py-2.5 text-sm text-md-error transition-colors hover:bg-md-error-container/40 focus:outline-none focus-visible:ring-2 focus-visible:ring-md-error"
        >
          {t("settings.reset_data")}
        </button>
      </div>
    </div>
  );
}
