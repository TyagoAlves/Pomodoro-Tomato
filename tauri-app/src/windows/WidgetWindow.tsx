/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { useEffect, useState, type MouseEvent } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Eye, Move, X } from "lucide-react";
import { usePomodoroEngine } from "../hooks/usePomodoroEngine";
import { useTranslation } from "../i18n/I18nContext";
import {
  DEFAULT_WIDGET_SETTINGS,
  invokeCloseWidget,
  invokeGetWidgetSettings,
  invokeUpdateWidgetSettings,
  isTauriRuntime,
  listenWidgetSettingsUpdated,
  type WidgetSettingsRecord,
} from "../lib/tauri";

/**
 * Independent floating transparent Pomodoro widget (S4.2):
 * - Transparent window background ready for desktop overlay & OBS Studio Window Capture.
 * - Synced live via Rust `timer:state` (BigInt revision), `preferences:updated`, and `widget:settings-updated`.
 * - Two modes:
 *   - Edit Mode: draggable (`data-tauri-drag-region`), shows quick switch to OBS Presentation Mode & close.
 *   - OBS Presentation Mode: clean borderless overlay with OS click-through enabled.
 */
export function WidgetWindow() {
  const { t } = useTranslation();
  const { timerState, currentTopic } = usePomodoroEngine();
  const [widgetSettings, setWidgetSettings] = useState<WidgetSettingsRecord>(
    DEFAULT_WIDGET_SETTINGS
  );

  useEffect(() => {
    // Ensure transparent document root in widget webview
    document.documentElement.style.background = "transparent";
    document.body.style.background = "transparent";

    let active = true;
    let unlisten: (() => void) | null = null;

    invokeGetWidgetSettings()
      .then((s) => {
        if (active) setWidgetSettings(s);
      })
      .catch(() => {});

    if (isTauriRuntime()) {
      listenWidgetSettingsUpdated((s) => {
        if (active) setWidgetSettings(s);
      })
        .then((fn) => {
          if (!active) fn();
          else unlisten = fn;
        })
        .catch(() => {});
    }

    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, []);

  const isPresentation = widgetSettings.mode === "presentation";
  const isFocus = timerState.mode === "focus";

  const modeLabel =
    timerState.mode === "focus"
      ? t("timer.mode.focus")
      : timerState.mode === "short_break"
        ? t("timer.mode.short_break")
        : t("timer.mode.long_break");

  const ringStroke = isFocus ? "var(--md-primary)" : "var(--md-tertiary)";
  const radius = 26;
  const circumference = 2 * Math.PI * radius;
  const strokeDashoffset =
    circumference * (1 - Math.min(1, Math.max(0, timerState.progress)));

  const handleEnterPresentation = () => {
    const next: WidgetSettingsRecord = {
      ...widgetSettings,
      mode: "presentation",
      clickThrough: true,
    };
    setWidgetSettings(next);
    void invokeUpdateWidgetSettings(next).catch(() => {});
  };

  const handleClose = () => {
    void invokeCloseWidget().catch(() => {});
  };

  const handleDragMouseDown = (event: MouseEvent<HTMLDivElement>) => {
    if (isPresentation || event.button !== 0) return;
    if ((event.target as HTMLElement).closest("button")) return;
    if (isTauriRuntime()) {
      void getCurrentWindow()
        .startDragging()
        .catch(() => {});
    }
  };

  return (
    <div
      data-widget-mode={widgetSettings.mode}
      className="flex h-screen w-screen select-none items-center justify-center bg-transparent p-2"
    >
      <div
        data-tauri-drag-region={!isPresentation ? true : undefined}
        onMouseDown={handleDragMouseDown}
        className={`relative flex h-full w-full flex-col justify-center rounded-[28px] px-4 py-3 backdrop-blur-md transition-all ${
          isPresentation
            ? "bg-md-surface-container/85 shadow-lg"
            : "cursor-grab border-2 border-dashed border-md-primary/70 bg-md-surface-container/95 shadow-xl active:cursor-grabbing"
        }`}
      >
        {!isPresentation && (
          <div
            data-tauri-drag-region
            className="mb-1.5 flex items-center justify-between gap-2 text-[11px] text-md-on-surface-variant"
          >
            <span className="font-tomato-expressive flex items-center gap-1 text-md-primary">
              <Move className="h-3.5 w-3.5" aria-hidden="true" />
              {t("widget.edit_mode")}
            </span>
            <div className="flex items-center gap-1">
              <button
                type="button"
                onClick={handleEnterPresentation}
                title={t("widget.presentation_mode")}
                className="font-tomato-expressive flex cursor-pointer items-center gap-1 rounded-full bg-md-primary-container px-2 py-0.5 text-[10px] text-md-on-primary-container hover:opacity-90"
              >
                <Eye className="h-3 w-3" aria-hidden="true" />
                <span>OBS</span>
              </button>
              <button
                type="button"
                onClick={handleClose}
                aria-label={t("widget.close")}
                className="flex h-5 w-5 cursor-pointer items-center justify-center rounded-full bg-md-surface-container-highest text-md-on-surface-variant hover:bg-md-error-container hover:text-md-on-error-container"
              >
                <X className="h-3 w-3" aria-hidden="true" />
              </button>
            </div>
          </div>
        )}

        <div
          data-tauri-drag-region={!isPresentation ? true : undefined}
          className="flex items-center gap-3.5"
        >
          <svg
            viewBox="0 0 64 64"
            className="h-14 w-14 shrink-0 -rotate-90"
            aria-hidden="true"
          >
            <circle
              cx="32"
              cy="32"
              r={radius}
              fill="none"
              stroke="var(--md-surface-container-highest)"
              strokeWidth="6"
            />
            <circle
              cx="32"
              cy="32"
              r={radius}
              fill="none"
              stroke={ringStroke}
              strokeWidth="6"
              strokeLinecap="round"
              strokeDasharray={circumference}
              strokeDashoffset={strokeDashoffset}
            />
          </svg>

          <div className="min-w-0 flex-1">
            <div className="font-tomato-clock text-4xl leading-none tracking-tight text-md-on-surface tabular-nums">
              {timerState.timeStr}
            </div>
            <div className="mt-1 flex items-center gap-1.5 truncate text-xs">
              <span
                className={`font-tomato-expressive ${
                  isFocus ? "text-md-primary" : "text-md-tertiary"
                }`}
              >
                {modeLabel}
              </span>
              <span className="text-md-outline">·</span>
              <span className="font-tomato-regular truncate text-md-on-surface-variant">
                {(currentTopic.id === "1" || currentTopic.id === "default") &&
                currentTopic.name === "Default"
                  ? t("topic.default_name")
                  : currentTopic.name}
              </span>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
