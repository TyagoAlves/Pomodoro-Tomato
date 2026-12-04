/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

export type StatsPeriod = "last_week" | "last_month" | "last_year";

export interface ChartPoint {
  label: string;
  fullLabel: string;
  minutes: number;
}

export interface TimeOfDayBucket {
  label: string;
  range: string;
  minutes: number;
}

export interface PeriodStatsSample {
  id: StatsPeriod;
  title: string;
  avgFocusMinutesPerDay: number;
  totalFocusMinutes: number;
  totalBreakMinutes: number;
  goalMinutes: number;
  series: ChartPoint[];
  timeOfDay: TimeOfDayBucket[];
}

export function formatDurationHm(totalMinutes: number): string {
  const safe = Math.max(0, Math.round(totalMinutes));
  const hours = Math.floor(safe / 60);
  const mins = safe % 60;
  if (hours === 0) return `${mins}m`;
  if (mins === 0) return `${hours}h`;
  return `${hours}h ${mins}m`;
}

export const TODAY_STATS_SAMPLE = {
  focusMinutes: 433, // 7h 13m
  breakMinutes: 86, // 1h 26m
};

export const LIFETIME_FOCUS_MINUTES_SAMPLE = 24755; // 412h 35m

export const DAILY_GOAL_MINUTES_SAMPLE = 300; // 5h

export const LAST_WEEK_SAMPLE: PeriodStatsSample = {
  id: "last_week",
  title: "Last week",
  avgFocusMinutesPerDay: 364, // 6h 4m
  totalFocusMinutes: 2548,
  totalBreakMinutes: 510,
  goalMinutes: DAILY_GOAL_MINUTES_SAMPLE,
  series: [
    { label: "W", fullLabel: "Wednesday", minutes: 315 },
    { label: "T", fullLabel: "Thursday", minutes: 380 },
    { label: "F", fullLabel: "Friday", minutes: 235 },
    { label: "S", fullLabel: "Saturday", minutes: 165 },
    { label: "S", fullLabel: "Sunday", minutes: 395 },
    { label: "M", fullLabel: "Monday", minutes: 510 },
    { label: "T", fullLabel: "Tuesday", minutes: 410 },
  ],
  timeOfDay: [
    { label: "Morning", range: "06:00 – 12:00", minutes: 145 },
    { label: "Afternoon", range: "12:00 – 18:00", minutes: 158 },
    { label: "Evening", range: "18:00 – 00:00", minutes: 52 },
    { label: "Night", range: "00:00 – 06:00", minutes: 9 },
  ],
};

const MONTH_MINUTES = [
  240, 310, 180, 420, 390, 150, 290, 360, 440, 320, 275, 480, 210, 195, 350,
  410, 385, 260, 330, 455, 295, 170, 340, 425, 375, 490, 315, 380, 235, 410,
];

export const LAST_MONTH_SAMPLE: PeriodStatsSample = {
  id: "last_month",
  title: "Last month",
  avgFocusMinutesPerDay: 341, // 5h 41m
  totalFocusMinutes: 10230,
  totalBreakMinutes: 2040,
  goalMinutes: DAILY_GOAL_MINUTES_SAMPLE,
  series: MONTH_MINUTES.map((minutes, i) => ({
    label: i % 5 === 0 || i === MONTH_MINUTES.length - 1 ? `${i + 1}` : "",
    fullLabel: `Day ${i + 1}`,
    minutes,
  })),
  timeOfDay: [
    { label: "Morning", range: "06:00 – 12:00", minutes: 132 },
    { label: "Afternoon", range: "12:00 – 18:00", minutes: 144 },
    { label: "Evening", range: "18:00 – 00:00", minutes: 55 },
    { label: "Night", range: "00:00 – 06:00", minutes: 10 },
  ],
};

export const LAST_YEAR_SAMPLE: PeriodStatsSample = {
  id: "last_year",
  title: "Last year",
  avgFocusMinutesPerDay: 292, // 4h 52m
  totalFocusMinutes: 106580,
  totalBreakMinutes: 21100,
  goalMinutes: DAILY_GOAL_MINUTES_SAMPLE,
  series: [
    { label: "Jan", fullLabel: "January", minutes: 245 },
    { label: "Feb", fullLabel: "February", minutes: 268 },
    { label: "Mar", fullLabel: "March", minutes: 310 },
    { label: "Apr", fullLabel: "April", minutes: 295 },
    { label: "May", fullLabel: "May", minutes: 340 },
    { label: "Jun", fullLabel: "June", minutes: 275 },
    { label: "Jul", fullLabel: "July", minutes: 260 },
    { label: "Aug", fullLabel: "August", minutes: 315 },
    { label: "Sep", fullLabel: "September", minutes: 350 },
    { label: "Oct", fullLabel: "October", minutes: 325 },
    { label: "Nov", fullLabel: "November", minutes: 365 },
    { label: "Dec", fullLabel: "December", minutes: 341 },
  ],
  timeOfDay: [
    { label: "Morning", range: "06:00 – 12:00", minutes: 112 },
    { label: "Afternoon", range: "12:00 – 18:00", minutes: 126 },
    { label: "Evening", range: "18:00 – 00:00", minutes: 46 },
    { label: "Night", range: "00:00 – 06:00", minutes: 8 },
  ],
};

export const PERIOD_SAMPLES: Record<StatsPeriod, PeriodStatsSample> = {
  last_week: LAST_WEEK_SAMPLE,
  last_month: LAST_MONTH_SAMPLE,
  last_year: LAST_YEAR_SAMPLE,
};

/** Deterministic 16-week × 7-day sample heatmap intensities (0..4) for Last Year detail */
export const YEAR_HEATMAP_SAMPLE: number[][] = Array.from(
  { length: 16 },
  (_, week) =>
    Array.from({ length: 7 }, (_, day) => {
      const seed = (week * 7 + day * 3 + (week % 3)) % 9;
      if (seed === 0) return 0;
      if (seed <= 2) return 1;
      if (seed <= 4) return 2;
      if (seed <= 6) return 3;
      return 4;
    })
);
