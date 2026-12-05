/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { CheckCircle2, Circle, CircleDot } from "lucide-react";
import {
  SegmentedListGroup,
  SegmentedListItem,
} from "../../components/m3/SegmentedList";
import { useTranslation } from "../../i18n/I18nContext";
import {
  formatMinutes,
  type TimerPreviewState,
  type TopicPreview,
} from "./types";

interface TimerSupportingPaneProps {
  timerState: TimerPreviewState;
  currentTopic: TopicPreview;
}

type SessionItemStatus = "in_progress" | "completed" | "not_started";

function StatusIcon({ status }: { status: SessionItemStatus }) {
  if (status === "in_progress") {
    return <CircleDot className="h-6 w-6" aria-hidden="true" />;
  }
  if (status === "completed") {
    return <CheckCircle2 className="h-6 w-6" aria-hidden="true" />;
  }
  return <Circle className="h-6 w-6 opacity-65" aria-hidden="true" />;
}

/**
 * Faithful Material 3 Expressive TimerSupportingPane mirroring
 * shared/.../ui/timerScreen/TimerSupportingPane.kt:
 * - Right supporting pane on >= 840px screens
 * - "Up next" expressive header
 * - Grouped pairs of SegmentedListItem (Focus + Short/Long Break) for each cycle
 */
export function TimerSupportingPane({
  timerState,
  currentTopic,
}: TimerSupportingPaneProps) {
  const { t } = useTranslation();
  const isFocus = timerState.mode === "focus";
  const sessions = Array.from(
    { length: timerState.totalFocusCount },
    (_, index) => index
  );

  return (
    <div className="flex h-full flex-col px-4 pb-36 pt-5">
      <header className="px-2 pb-4">
        <h2 className="font-tomato-topbar text-2xl leading-8 text-md-on-surface">
          {t("timer.up_next")}
        </h2>
      </header>

      <div className="flex flex-col gap-2">
        {sessions.map((idx) => {
          const sessionNumber = idx + 1; // 1-indexed matching Kotlin currentFocusCount
          const isCurrentSession =
            sessionNumber === timerState.currentFocusCount;
          const isLastCycle = idx === timerState.totalFocusCount - 1;

          const focusStatus: SessionItemStatus =
            isCurrentSession && isFocus
              ? "in_progress"
              : idx < timerState.currentFocusCount
                ? "completed"
                : "not_started";

          const breakStatus: SessionItemStatus =
            isCurrentSession && !isFocus
              ? "in_progress"
              : sessionNumber < timerState.currentFocusCount
                ? "completed"
                : "not_started";

          const cycleDisabled = sessionNumber < timerState.currentFocusCount;

          return (
            <SegmentedListGroup key={sessionNumber}>
              <SegmentedListItem
                index={0}
                count={2}
                title={t("timer.mode.focus")}
                supporting={formatMinutes(currentTopic.focusMinutes)}
                leading={<StatusIcon status={focusStatus} />}
                selected={isCurrentSession && isFocus}
                disabled={cycleDisabled}
              />
              <SegmentedListItem
                index={1}
                count={2}
                title={
                  isLastCycle
                    ? t("timer.mode.long_break")
                    : t("timer.mode.short_break")
                }
                supporting={
                  isLastCycle
                    ? formatMinutes(currentTopic.longBreakMinutes)
                    : formatMinutes(currentTopic.shortBreakMinutes)
                }
                leading={<StatusIcon status={breakStatus} />}
                selected={isCurrentSession && !isFocus}
                disabled={cycleDisabled}
              />
            </SegmentedListGroup>
          );
        })}
      </div>
    </div>
  );
}
