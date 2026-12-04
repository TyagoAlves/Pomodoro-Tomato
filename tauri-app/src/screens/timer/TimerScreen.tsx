/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { SupportingPaneLayout } from "../../components/m3/AdaptivePanes";
import { TimerMainPane } from "./TimerMainPane";
import { TimerSupportingPane } from "./TimerSupportingPane";
import type { TimerPreviewState, TopicPreview } from "./types";

interface TimerScreenProps {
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

export function TimerScreen(props: TimerScreenProps) {
  return (
    <SupportingPaneLayout
      main={<TimerMainPane {...props} />}
      supporting={
        <TimerSupportingPane
          timerState={props.timerState}
          currentTopic={props.currentTopic}
        />
      }
    />
  );
}
