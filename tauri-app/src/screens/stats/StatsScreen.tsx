/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { useMemo, useState } from "react";
import { ListDetailLayout } from "../../components/m3/AdaptivePanes";
import type { LiveStatsBundle } from "../../hooks/usePomodoroEngine";
import type { StatsRangeResult } from "../../lib/tauri";
import {
  DAILY_GOAL_MINUTES_SAMPLE,
  LAST_MONTH_SAMPLE,
  LAST_WEEK_SAMPLE,
  LAST_YEAR_SAMPLE,
  LIFETIME_FOCUS_MINUTES_SAMPLE,
  PERIOD_SAMPLES,
  TODAY_STATS_SAMPLE,
  type PeriodStatsSample,
  type StatsPeriod,
} from "./sampleData";
import { StatsDetailPane } from "./StatsDetailPane";
import { StatsMainPane } from "./StatsMainPane";

interface StatsScreenProps {
  liveStats?: LiveStatsBundle | null;
}

function msToMinutes(ms: number): number {
  return Math.round(ms / 60_000);
}

function toPeriodSample(
  id: StatsPeriod,
  title: string,
  range: StatsRangeResult | null,
  fallback: PeriodStatsSample
): PeriodStatsSample {
  if (!range) return fallback;
  const totalFocusMinutes = msToMinutes(range.summary.totalFocusTimeMs);
  const totalBreakMinutes = msToMinutes(range.summary.breakTimeMs);
  const divisor = Math.max(1, range.summary.activeDays);
  const avgFocusMinutesPerDay = Math.round(totalFocusMinutes / divisor);

  const series =
    range.daily.length > 0
      ? range.daily.map((d) => ({
          label: d.date.slice(8, 10),
          fullLabel: d.date,
          minutes: msToMinutes(d.totalFocusTimeMs),
        }))
      : [{ label: "—", fullLabel: range.summary.endDate, minutes: 0 }];

  return {
    id,
    title,
    avgFocusMinutesPerDay,
    totalFocusMinutes,
    totalBreakMinutes,
    goalMinutes: DAILY_GOAL_MINUTES_SAMPLE,
    series,
    timeOfDay: [
      {
        label: "Morning",
        range: "06:00 – 12:00",
        minutes: Math.round(msToMinutes(range.summary.focusTimeQ1Ms) / divisor),
      },
      {
        label: "Afternoon",
        range: "12:00 – 18:00",
        minutes: Math.round(msToMinutes(range.summary.focusTimeQ2Ms) / divisor),
      },
      {
        label: "Evening",
        range: "18:00 – 00:00",
        minutes: Math.round(msToMinutes(range.summary.focusTimeQ3Ms) / divisor),
      },
      {
        label: "Night",
        range: "00:00 – 06:00",
        minutes: Math.round(msToMinutes(range.summary.focusTimeQ4Ms) / divisor),
      },
    ],
  };
}

export function StatsScreen({ liveStats }: StatsScreenProps) {
  const [selectedPeriod, setSelectedPeriod] = useState<StatsPeriod | null>(
    "last_week"
  );

  const resolved = useMemo(() => {
    if (!liveStats) {
      return {
        isLive: false,
        today: TODAY_STATS_SAMPLE,
        lifetimeFocusMinutes: LIFETIME_FOCUS_MINUTES_SAMPLE,
        periods: PERIOD_SAMPLES,
      };
    }

    const periods: Record<StatsPeriod, PeriodStatsSample> = {
      last_week: toPeriodSample(
        "last_week",
        "Last week",
        liveStats.lastWeek,
        LAST_WEEK_SAMPLE
      ),
      last_month: toPeriodSample(
        "last_month",
        "Last month",
        liveStats.lastMonth,
        LAST_MONTH_SAMPLE
      ),
      last_year: toPeriodSample(
        "last_year",
        "Last year",
        liveStats.lastYear,
        LAST_YEAR_SAMPLE
      ),
    };

    return {
      isLive: true,
      today: {
        focusMinutes: msToMinutes(
          liveStats.today?.summary.totalFocusTimeMs ?? 0
        ),
        breakMinutes: msToMinutes(liveStats.today?.summary.breakTimeMs ?? 0),
      },
      lifetimeFocusMinutes: msToMinutes(
        liveStats.lastYear?.summary.totalFocusTimeMs ?? 0
      ),
      periods,
    };
  }, [liveStats]);

  return (
    <ListDetailLayout
      hasActiveDetail={selectedPeriod !== null}
      list={
        <StatsMainPane
          selectedPeriod={selectedPeriod}
          onSelectPeriod={setSelectedPeriod}
          todayStats={resolved.today}
          periods={resolved.periods}
          lifetimeFocusMinutes={resolved.lifetimeFocusMinutes}
        />
      }
      detail={
        <StatsDetailPane
          period={selectedPeriod}
          periodData={selectedPeriod ? resolved.periods[selectedPeriod] : null}
          isLive={resolved.isLive}
          onBack={() => setSelectedPeriod(null)}
        />
      }
    />
  );
}
