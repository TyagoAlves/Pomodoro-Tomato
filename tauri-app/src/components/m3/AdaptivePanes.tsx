/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import type { ReactNode } from "react";
import type { LucideIcon } from "lucide-react";

interface SupportingPaneLayoutProps {
  main: ReactNode;
  supporting: ReactNode;
}

/**
 * Mirrors Material 3 SupportingPaneScaffold used in TimerScreen.kt:
 * single-pane on narrow viewports, 2-pane (main + right supporting pane) at >= 840px.
 */
export function SupportingPaneLayout({
  main,
  supporting,
}: SupportingPaneLayoutProps) {
  return (
    <div className="flex h-full w-full overflow-hidden">
      <div className="flex min-w-0 flex-1 flex-col overflow-y-auto">{main}</div>
      <aside className="hidden h-full w-[360px] shrink-0 flex-col overflow-y-auto border-l border-md-outline-variant/25 bg-tomato-detail-bar min-[840px]:flex lg:w-[400px]">
        {supporting}
      </aside>
    </div>
  );
}

interface ListDetailLayoutProps {
  list: ReactNode;
  detail: ReactNode;
  hasActiveDetail?: boolean;
}

/**
 * Mirrors Material 3 ListDetailSceneStrategy used in StatsScreen.kt and SettingsScreen.kt:
 * shows list or detail on narrow screens, and side-by-side panes at >= 840px.
 */
export function ListDetailLayout({
  list,
  detail,
  hasActiveDetail = false,
}: ListDetailLayoutProps) {
  return (
    <div className="flex h-full w-full overflow-hidden bg-tomato-top-bar">
      <div
        className={`h-full w-full shrink-0 flex-col overflow-y-auto min-[840px]:flex min-[840px]:w-[380px] lg:w-[420px] ${
          hasActiveDetail ? "hidden" : "flex"
        }`}
      >
        {list}
      </div>
      <div
        className={`h-full min-w-0 flex-1 flex-col overflow-y-auto bg-md-surface min-[840px]:flex ${
          hasActiveDetail ? "flex" : "hidden"
        }`}
      >
        {detail}
      </div>
    </div>
  );
}

interface DetailPlaceholderProps {
  icon: LucideIcon;
  label?: string;
}

/**
 * Mirrors DetailPlaceholder.kt shown in empty detail panes on wide desktop screens.
 */
export function DetailPlaceholder({
  icon: Icon,
  label,
}: DetailPlaceholderProps) {
  return (
    <div className="flex h-full w-full flex-col items-center justify-center gap-3 p-8 text-center">
      <div className="flex h-20 w-20 items-center justify-center rounded-[28px] bg-md-surface-container text-md-on-surface-variant/60">
        <Icon className="h-10 w-10" aria-hidden="true" />
      </div>
      {label && (
        <p className="font-tomato-regular max-w-xs text-sm text-md-on-surface-variant">
          {label}
        </p>
      )}
    </div>
  );
}
