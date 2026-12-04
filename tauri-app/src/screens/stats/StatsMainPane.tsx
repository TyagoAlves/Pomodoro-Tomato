/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { BarChart2 } from "lucide-react";
import {
  formatDurationHm,
  LAST_MONTH_SAMPLE,
  LAST_WEEK_SAMPLE,
  LAST_YEAR_SAMPLE,
  LIFETIME_FOCUS_MINUTES_SAMPLE,
  TODAY_STATS_SAMPLE,
  type StatsPeriod,
} from "./sampleData";
import { TimeColumnChart, TimeLineChart } from "./StatsCharts";

interface StatsMainPaneProps {
  selectedPeriod: StatsPeriod | null;
  onSelectPeriod: (period: StatsPeriod) => void;
}

/**
 * Faithful Material 3 Expressive StatsMainScreen mirroring
 * shared/.../ui/statsScreen/screens/StatsMainScreen.kt:
 * - Centered 32sp "Stats" header
 * - "Today" Focus & Break tonal cards
 * - Grouped 3-card block (Last week, Last month, Last year) with 2px gap
 * - "Lifetime" summary card
 */
export function StatsMainPane({
  selectedPeriod,
  onSelectPeriod,
}: StatsMainPaneProps) {
  const cardRing = (period: StatsPeriod) =>
    selectedPeriod === period
      ? "ring-2 ring-inset ring-md-primary/70"
      : "hover:bg-md-surface-container-highest/60";

  return (
    <div className="flex flex-col gap-3 px-4 pb-36 pt-5">
      <header className="pb-1">
        <h1 className="font-tomato-topbar text-center text-[32px] leading-8 text-md-on-surface">
          Stats
        </h1>
      </header>

      {/* Today Section */}
      <section aria-label="Estatísticas de hoje" className="space-y-2.5">
        <h2 className="font-tomato-topbar px-2 text-xl text-md-on-surface">
          Today
        </h2>
        <div className="grid grid-cols-2 gap-2">
          <div className="rounded-[24px] bg-md-primary-container p-4 text-md-on-primary-container">
            <p className="font-tomato-expressive text-sm">Focus</p>
            <p className="font-tomato-expressive mt-1 text-[30px] leading-9 tabular-nums">
              {formatDurationHm(TODAY_STATS_SAMPLE.focusMinutes)}
            </p>
          </div>
          <div className="rounded-[24px] bg-md-tertiary-container p-4 text-md-on-tertiary-container">
            <p className="font-tomato-expressive text-sm">Break</p>
            <p className="font-tomato-expressive mt-1 text-[30px] leading-9 tabular-nums">
              {formatDurationHm(TODAY_STATS_SAMPLE.breakMinutes)}
            </p>
          </div>
        </div>
      </section>

      {/* Grouped Period Cards (Last week, Last month, Last year) */}
      <section aria-label="Resumo por período" className="flex flex-col gap-[2px]">
        {/* Last week */}
        <button
          type="button"
          onClick={() => onSelectPeriod("last_week")}
          aria-pressed={selectedPeriod === "last_week"}
          className={`flex w-full cursor-pointer flex-col gap-3 rounded-t-[20px] rounded-b-[4px] bg-tomato-list-item p-5 text-left transition-all focus:outline-none focus-visible:ring-2 focus-visible:ring-md-primary ${cardRing("last_week")}`}
        >
          <div className="flex items-center justify-between">
            <h3 className="font-tomato-topbar text-xl text-md-on-surface">
              {LAST_WEEK_SAMPLE.title}
            </h3>
            <BarChart2
              className="h-5 w-5 text-md-on-surface-variant"
              aria-hidden="true"
            />
          </div>
          <div className="flex items-baseline gap-2">
            <span className="font-tomato-expressive text-3xl tabular-nums text-md-on-surface">
              {formatDurationHm(LAST_WEEK_SAMPLE.avgFocusMinutesPerDay)}
            </span>
            <span className="font-tomato-expressive text-xs text-md-on-surface-variant">
              focus per day (avg)
            </span>
          </div>
          <TimeColumnChart
            data={LAST_WEEK_SAMPLE.series}
            goalMinutes={LAST_WEEK_SAMPLE.goalMinutes}
            compact
            barVariant="wide"
            ariaLabel="Gráfico semanal de foco"
          />
        </button>

        {/* Last month */}
        <button
          type="button"
          onClick={() => onSelectPeriod("last_month")}
          aria-pressed={selectedPeriod === "last_month"}
          className={`flex w-full cursor-pointer flex-col gap-3 rounded-[4px] bg-tomato-list-item p-5 text-left transition-all focus:outline-none focus-visible:ring-2 focus-visible:ring-md-primary ${cardRing("last_month")}`}
        >
          <div className="flex items-center justify-between">
            <h3 className="font-tomato-topbar text-xl text-md-on-surface">
              {LAST_MONTH_SAMPLE.title}
            </h3>
            <BarChart2
              className="h-5 w-5 text-md-on-surface-variant"
              aria-hidden="true"
            />
          </div>
          <div className="flex items-baseline gap-2">
            <span className="font-tomato-expressive text-3xl tabular-nums text-md-on-surface">
              {formatDurationHm(LAST_MONTH_SAMPLE.avgFocusMinutesPerDay)}
            </span>
            <span className="font-tomato-expressive text-xs text-md-on-surface-variant">
              focus per day (avg)
            </span>
          </div>
          <TimeColumnChart
            data={LAST_MONTH_SAMPLE.series}
            goalMinutes={LAST_MONTH_SAMPLE.goalMinutes}
            compact
            barVariant="slim"
            ariaLabel="Gráfico mensal de foco"
          />
        </button>

        {/* Last year */}
        <button
          type="button"
          onClick={() => onSelectPeriod("last_year")}
          aria-pressed={selectedPeriod === "last_year"}
          className={`flex w-full cursor-pointer flex-col gap-3 rounded-t-[4px] rounded-b-[20px] bg-tomato-list-item p-5 text-left transition-all focus:outline-none focus-visible:ring-2 focus-visible:ring-md-primary ${cardRing("last_year")}`}
        >
          <div className="flex items-center justify-between">
            <h3 className="font-tomato-topbar text-xl text-md-on-surface">
              {LAST_YEAR_SAMPLE.title}
            </h3>
            <BarChart2
              className="h-5 w-5 text-md-on-surface-variant"
              aria-hidden="true"
            />
          </div>
          <div className="flex items-baseline gap-2">
            <span className="font-tomato-expressive text-3xl tabular-nums text-md-on-surface">
              {formatDurationHm(LAST_YEAR_SAMPLE.avgFocusMinutesPerDay)}
            </span>
            <span className="font-tomato-expressive text-xs text-md-on-surface-variant">
              focus per day (avg)
            </span>
          </div>
          <TimeLineChart
            data={LAST_YEAR_SAMPLE.series}
            goalMinutes={LAST_YEAR_SAMPLE.goalMinutes}
            compact
            ariaLabel="Gráfico anual de foco"
          />
        </button>
      </section>

      {/* Lifetime Card */}
      <section
        aria-label="Total acumulado"
        className="flex flex-col gap-2 rounded-[20px] bg-tomato-list-item p-5"
      >
        <h3 className="font-tomato-expressive text-xl text-md-on-surface">
          Lifetime
        </h3>
        <div className="flex items-baseline gap-2">
          <span className="font-tomato-expressive text-3xl tabular-nums text-md-on-surface">
            {formatDurationHm(LIFETIME_FOCUS_MINUTES_SAMPLE)}
          </span>
          <span className="font-tomato-expressive text-xs text-md-on-surface-variant">
            total
          </span>
        </div>
      </section>
    </div>
  );
}
