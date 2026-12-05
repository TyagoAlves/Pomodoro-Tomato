/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { useEffect, useRef, useState } from "react";
import {
  BellOff,
  Check,
  Pause,
  PictureInPicture2,
  Play,
  Plus,
  RotateCcw,
  Settings,
  SkipForward,
  Tag,
} from "lucide-react";
import { useTranslation } from "../../i18n/I18nContext";
import { invokeOpenWidget } from "../../lib/tauri";
import { TimerProgressIndicator } from "./TimerProgressIndicator";
import type { TimerMode, TimerPreviewState, TopicPreview } from "./types";

interface TimerMainPaneProps {
  timerState: TimerPreviewState;
  topics: TopicPreview[];
  currentTopic: TopicPreview;
  brandName: string;
  onTogglePlay: () => void;
  onReset: () => void;
  onUndoReset: () => void;
  onSkip: () => void;
  onStopAlarm?: () => void;
  onSelectTopic: (topic: TopicPreview) => void;
  onOpenTopicSettings: () => void;
  snackbarVisible: boolean;
  onDismissSnackbar: () => void;
}

/**
 * Faithful Material 3 Expressive TimerMainPane mirroring
 * shared/.../ui/timerScreen/TimerMainPane.kt:
 * - Centered TopAppBar with 32sp Google Sans Flex title + topic subtitle + topic DropdownMenu
 * - 350dp max circular/wavy 16dp progress ring + 72sp clock + toggleable session counter
 * - Expressive ButtonGroup: Play/Pause (128x96 morphing), Reset (96x96), Skip (64x96)
 * - Compact "Up next" block on narrow viewports (< 840px)
 */
export function TimerMainPane({
  timerState,
  topics,
  currentTopic,
  brandName,
  onTogglePlay,
  onReset,
  onUndoReset,
  onSkip,
  onStopAlarm,
  onSelectTopic,
  onOpenTopicSettings,
  snackbarVisible,
  onDismissSnackbar,
}: TimerMainPaneProps) {
  const { t } = useTranslation();
  const [showSessionCount, setShowSessionCount] = useState(
    timerState.showBrandTitle
  );
  const [topicMenuOpen, setTopicMenuOpen] = useState(false);
  const menuRef = useRef<HTMLDivElement>(null);

  const translatedModeLabel = (mode: TimerMode): string => {
    switch (mode) {
      case "focus":
        return t("timer.mode.focus");
      case "short_break":
        return t("timer.mode.short_break");
      case "long_break":
        return t("timer.mode.long_break");
    }
  };

  useEffect(() => {
    setShowSessionCount(timerState.showBrandTitle);
  }, [timerState.showBrandTitle]);

  useEffect(() => {
    if (!topicMenuOpen) return;
    const handleOutside = (event: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(event.target as Node)) {
        setTopicMenuOpen(false);
      }
    };
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setTopicMenuOpen(false);
      }
    };
    document.addEventListener("mousedown", handleOutside);
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("mousedown", handleOutside);
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [topicMenuOpen]);

  const formatTopicName = (topic: TopicPreview) =>
    (topic.id === "1" || topic.id === "default") && topic.name === "Default"
      ? t("topic.default_name")
      : topic.name;

  const isFocus = timerState.mode === "focus";
  const canSwitchTopic = !timerState.running;

  const titleColorClass = timerState.showBrandTitle
    ? "text-md-error"
    : isFocus
      ? "text-md-primary"
      : "text-md-tertiary";

  const titleText = timerState.showBrandTitle
    ? brandName
    : translatedModeLabel(timerState.mode);

  const playButtonTone = timerState.running
    ? isFocus
      ? "bg-md-primary text-md-on-primary rounded-[28px]"
      : "bg-md-tertiary text-md-on-tertiary rounded-[28px]"
    : "bg-md-surface-container-highest text-md-on-surface rounded-full hover:bg-md-secondary-container/70";

  const secondaryButtonTone = isFocus
    ? "bg-md-secondary-container text-md-on-secondary-container hover:brightness-95 dark:hover:brightness-110"
    : "bg-md-tertiary-container text-md-on-tertiary-container hover:brightness-95 dark:hover:brightness-110";

  const clockSizeClass =
    timerState.timeStr.length < 6 ? "text-[72px]" : "text-[64px]";

  return (
    <div className="relative flex h-full w-full flex-col">
      {/* TopAppBar */}
      <header className="relative flex shrink-0 items-center justify-center px-4 pb-2 pt-5">
        {/* Floating Widget Quick Action (left side of TopAppBar) */}
        <div className="absolute left-3 top-4">
          <button
            type="button"
            onClick={() => void invokeOpenWidget().catch(() => {})}
            aria-label={t("widget.open")}
            title={t("widget.title")}
            className="flex h-10 w-10 cursor-pointer items-center justify-center rounded-full bg-md-surface-container-high text-md-on-surface-variant transition-all duration-200 hover:bg-md-surface-container-highest focus:outline-none focus-visible:ring-2 focus-visible:ring-md-primary"
          >
            <PictureInPicture2 className="h-5 w-5" aria-hidden="true" />
          </button>
        </div>

        <div className="flex flex-col items-center text-center">
          <h1
            className={`font-tomato-topbar text-[32px] leading-8 transition-colors duration-300 ${titleColorClass}`}
          >
            {titleText}
          </h1>
          <p className="font-tomato-regular mt-1 text-sm text-md-on-surface-variant">
            {formatTopicName(currentTopic)}
          </p>
        </div>

        {/* Topic Selector Action (right side of TopAppBar) */}
        <div ref={menuRef} className="absolute right-3 top-4">
          <button
            type="button"
            onClick={() => setTopicMenuOpen((prev) => !prev)}
            aria-label="Selecionar tópico"
            aria-expanded={topicMenuOpen}
            aria-haspopup="menu"
            className={`flex h-10 w-10 items-center justify-center transition-all duration-200 focus:outline-none focus-visible:ring-2 focus-visible:ring-md-primary ${
              topicMenuOpen
                ? "rounded-xl bg-md-secondary-container text-md-on-secondary-container"
                : "rounded-full bg-md-surface-container-high text-md-on-surface-variant hover:bg-md-surface-container-highest"
            }`}
          >
            <Tag className="h-5 w-5" aria-hidden="true" />
          </button>

          {topicMenuOpen && (
            <div
              role="menu"
              aria-label="Tópicos"
              className="absolute right-0 top-11 z-40 flex w-48 flex-col gap-1 rounded-[18px] bg-md-surface-container-high p-1.5 shadow-xl ring-1 ring-md-outline-variant/40"
            >
              {/* Group 1: Topics */}
              <div className="flex flex-col gap-[2px] overflow-hidden rounded-[12px]">
                {topics.map((topic, idx) => {
                  const selected = topic.id === currentTopic.id;
                  const radius =
                    topics.length === 1
                      ? "rounded-[12px]"
                      : idx === 0
                        ? "rounded-t-[12px] rounded-b-[4px]"
                        : idx === topics.length - 1
                          ? "rounded-t-[4px] rounded-b-[12px]"
                          : "rounded-[4px]";
                  return (
                    <button
                      key={topic.id}
                      type="button"
                      role="menuitemradio"
                      aria-checked={selected}
                      disabled={!canSwitchTopic}
                      onClick={() => {
                        if (canSwitchTopic) {
                          onSelectTopic(topic);
                          setTopicMenuOpen(false);
                        }
                      }}
                      className={`flex items-center justify-between px-3 py-2 text-left text-[13px] transition-colors ${radius} ${
                        selected
                          ? "bg-md-secondary-container text-md-on-secondary-container font-tomato-expressive"
                          : "bg-tomato-list-item text-md-on-surface font-tomato-regular hover:bg-md-surface-container-highest"
                      } ${!canSwitchTopic ? "cursor-not-allowed opacity-50" : "cursor-pointer"}`}
                    >
                      <span>{formatTopicName(topic)}</span>
                      {selected && (
                        <Check className="h-4 w-4 shrink-0" aria-hidden="true" />
                      )}
                    </button>
                  );
                })}
              </div>

              {/* Group 2: Actions */}
              <div className="flex flex-col gap-[2px] overflow-hidden rounded-[12px]">
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setTopicMenuOpen(false);
                    onOpenTopicSettings();
                  }}
                  className="font-tomato-regular flex cursor-pointer items-center gap-2 rounded-t-[12px] rounded-b-[4px] bg-tomato-list-item px-3 py-2 text-left text-[13px] text-md-on-surface transition-colors hover:bg-md-surface-container-highest"
                >
                  <Plus className="h-4 w-4 text-md-on-surface-variant" aria-hidden="true" />
                  <span>{t("timer.create_new_topic")}</span>
                </button>
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setTopicMenuOpen(false);
                    onOpenTopicSettings();
                  }}
                  className="font-tomato-regular flex cursor-pointer items-center gap-2 rounded-t-[4px] rounded-b-[12px] bg-tomato-list-item px-3 py-2 text-left text-[13px] text-md-on-surface transition-colors hover:bg-md-surface-container-highest"
                >
                  <Settings className="h-4 w-4 text-md-on-surface-variant" aria-hidden="true" />
                  <span>{t("timer.topic_settings")}</span>
                </button>
              </div>
            </div>
          )}
        </div>
      </header>

      {/* Center Scrollable Content */}
      <div className="flex flex-1 flex-col items-center justify-center px-6 pb-36 pt-2">
        {/* Progress Ring + Clock */}
        <div className="relative flex aspect-square w-full max-w-[330px] items-center justify-center">
          <div className="h-[90%] w-[90%]">
            <TimerProgressIndicator
              mode={timerState.mode}
              progress={timerState.progress}
              running={timerState.running}
            />
          </div>

          <button
            type="button"
            onClick={() => setShowSessionCount((prev) => !prev)}
            title="Clique para alternar contador de sessões"
            className="absolute flex cursor-pointer flex-col items-center justify-center rounded-[24px] px-4 py-2 transition-colors hover:bg-md-on-surface/5 focus:outline-none focus-visible:ring-2 focus-visible:ring-md-primary"
          >
            <span
              className={`font-tomato-clock leading-none text-md-on-surface transition-all duration-200 ${clockSizeClass}`}
            >
              {timerState.timeStr}
            </span>
            {showSessionCount && (
              <span className="font-tomato-expressive mt-1.5 text-[22px] leading-7 text-md-outline">
                {timerState.currentFocusCount} {t("timer.of")}{" "}
                {timerState.totalFocusCount}
              </span>
            )}
          </button>
        </div>

        {/* Stop Alarm Banner when AlarmRinging */}
        {timerState.alarmRinging && onStopAlarm && (
          <button
            type="button"
            onClick={onStopAlarm}
            className="font-tomato-expressive mt-3 flex cursor-pointer items-center gap-2 rounded-full bg-md-error px-5 py-2.5 text-sm text-md-on-error shadow-md transition-transform active:scale-95"
          >
            <BellOff className="h-4 w-4" aria-hidden="true" />
            <span>{t("timer.stop_alarm")}</span>
          </button>
        )}

        {/* Expressive ButtonGroup: Play/Pause (128x96), Reset (96x96), Skip (64x96) */}
        <div
          role="group"
          aria-label="Controles do temporizador"
          className="mt-4 flex items-center justify-center gap-2.5 p-2"
        >
          <button
            type="button"
            onClick={onTogglePlay}
            aria-pressed={timerState.running}
            aria-label={timerState.running ? "Pause" : "Play"}
            className={`flex h-24 w-32 cursor-pointer items-center justify-center transition-all duration-200 active:scale-95 focus:outline-none focus-visible:ring-2 focus-visible:ring-md-primary ${playButtonTone}`}
          >
            {timerState.running ? (
              <Pause className="h-8 w-8 fill-current" aria-hidden="true" />
            ) : (
              <Play
                className="h-8 w-8 translate-x-0.5 fill-current"
                aria-hidden="true"
              />
            )}
          </button>

          <button
            type="button"
            onClick={onReset}
            aria-label="Restart"
            className={`flex h-24 w-24 cursor-pointer items-center justify-center rounded-full transition-all duration-200 active:scale-95 focus:outline-none focus-visible:ring-2 focus-visible:ring-md-primary ${secondaryButtonTone}`}
          >
            <RotateCcw className="h-8 w-8" aria-hidden="true" />
          </button>

          <button
            type="button"
            onClick={onSkip}
            aria-label="Skip to next"
            className={`flex h-24 w-16 cursor-pointer items-center justify-center rounded-full transition-all duration-200 active:scale-95 focus:outline-none focus-visible:ring-2 focus-visible:ring-md-primary ${secondaryButtonTone}`}
          >
            <SkipForward className="h-8 w-8 fill-current" aria-hidden="true" />
          </button>
        </div>

        {/* Compact "Up next" block shown only on narrow viewports (< 840px) */}
        <div className="mt-6 flex flex-col items-center text-center min-[840px]:hidden">
          <span className="font-tomato-expressive text-sm text-md-on-surface-variant">
            {t("timer.up_next")}
          </span>
          <span
            className={`font-tomato-clock mt-0.5 text-[22px] leading-7 ${
              timerState.nextMode === "focus"
                ? "text-md-primary"
                : "text-md-tertiary"
            }`}
          >
            {timerState.nextTimeStr}
          </span>
          <span className="font-tomato-expressive text-base text-md-on-surface">
            {translatedModeLabel(timerState.nextMode)}
          </span>
        </div>
      </div>

      {/* Material 3 Snackbar for Reset / Undo */}
      {snackbarVisible && (
        <div
          role="status"
          className="absolute bottom-24 left-1/2 z-30 flex -translate-x-1/2 items-center gap-4 rounded-xl bg-md-inverse-surface px-4 py-3 text-sm text-md-inverse-on-surface shadow-lg"
        >
          <span className="font-tomato-regular">{t("timer.reset_snackbar")}</span>
          <button
            type="button"
            onClick={onUndoReset}
            className="font-tomato-expressive cursor-pointer text-md-inverse-primary hover:underline"
          >
            {t("timer.undo")}
          </button>
          <button
            type="button"
            onClick={onDismissSnackbar}
            aria-label="Fechar aviso"
            className="cursor-pointer text-xs opacity-70 hover:opacity-100"
          >
            ✕
          </button>
        </div>
      )}
    </div>
  );
}
