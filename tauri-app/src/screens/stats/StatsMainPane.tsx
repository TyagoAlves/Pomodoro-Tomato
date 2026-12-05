/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { BarChart2 } from "lucide-react";
import { useTranslation } from "../../i18n/I18nContext";
import {
  formatDurationHm,
  LAST_MONTH_SAMPLE,
  LAST_WEEK_SAMPLE,
  LAST_YEAR_SAMPLE,
  LIFETIME_FOCUS_MINUTES_SAMPLE,
  TODAY_STATS_SAMPLE,
  type PeriodStatsSample,
  type StatsPeriod,
} from "./sampleData";
import { TimeColumnChart, TimeLineChart } from "./StatsCharts";

interface StatsMainPaneProps {
  selectedPeriod: StatsPeriod | null;
  onSelectPeriod: (period: StatsPeriod) => void;
  todayStats?: { focusMinutes: number; breakMinutes: number };
  periods?: Record<StatsPeriod, PeriodStatsSample>;
  lifetimeFocusMinutes?: number;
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
  todayStats = TODAY_STATS_SAMPLE,
  periods,
  lifetimeFocusMinutes = LIFETIME_FOCUS_MINUTES_SAMPLE,
}: StatsMainPaneProps) {
  const { t } = useTranslation();
  const weekData = periods?.last_week ?? LAST_WEEK_SAMPLE;
  const monthData = periods?.last_month ?? LAST_MONTH_SAMPLE;
  const yearData = periods?.last_year ?? LAST_YEAR_SAMPLE;
  const cardRing = (period: StatsPeriod) =>
    selectedPeriod === period
      ? "ring-2 ring-inset ring-md-primary/70"
      : "hover:bg-md-surface-container-highest/60";

  return (
    <div className="flex flex-col gap-3 px-4 pb-36 pt-5">
      <header className="pb-1">
        <h1 className="font-tomato-topbar text-center text-[32px] leading-8 text-md-on-surface">
          {t("stats.title")}
        </h1>
      </header>

      {/* Today Section */}
      <section aria-label="Estatísticas de hoje" className="space-y-2.5">
        <h2 className="font-tomato-topbar px-2 text-xl text-md-on-surface">
          {t("stats.today")}
        </h2>
        <div className="grid grid-cols-2 gap-2">
          <div className="rounded-[24px] bg-md-primary-container p-4 text-md-on-primary-container">
            <p className="font-tomato-expressive text-sm">{t("stats.focus")}</p>
            <p className="font-tomato-expressive mt-1 text-[30px] leading-9 tabular-nums">
              {formatDurationHm(todayStats.focusMinutes)}
            </p>
          </div>
          <div className="rounded-[24px] bg-md-tertiary-container p-4 text-md-on-tertiary-container">
            <p className="font-tomato-expressive text-sm">{t("stats.break")}</p>
            <p className="font-tomato-expressive mt-1 text-[30px] leading-9 tabular-nums">
              {formatDurationHm(todayStats.breakMinutes)}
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
              {t("stats.last_week")}
            </h3>
            <BarChart2
              className="h-5 w-5 text-md-on-surface-variant"
              aria-hidden="true"
            />
          </div>
          <div className="flex items-baseline gap-2">
            <span className="font-tomato-expressive text-3xl tabular-nums text-md-on-surface">
              {formatDurationHm(weekData.avgFocusMinutesPerDay)}
            </span>
            <span className="font-tomato-expressive text-xs text-md-on-surface-variant">
              {t("stats.focus_per_day_avg")}
            </span>
          </div>
          <TimeColumnChart
            data={weekData.series}
            goalMinutes={weekData.goalMinutes}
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
              {t("stats.last_month")}
            </h3>
            <BarChart2
              className="h-5 w-5 text-md-on-surface-variant"
              aria-hidden="true"
            />
          </div>
          <div className="flex items-baseline gap-2">
            <span className="font-tomato-expressive text-3xl tabular-nums text-md-on-surface">
              {formatDurationHm(monthData.avgFocusMinutesPerDay)}
            </span>
            <span className="font-tomato-expressive text-xs text-md-on-surface-variant">
              {t("stats.focus_per_day_avg")}
            </span>
          </div>
          <TimeColumnChart
            data={monthData.series}
            goalMinutes={monthData.goalMinutes}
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
              {t("stats.last_year")}
            </h3>
            <BarChart2
              className="h-5 w-5 text-md-on-surface-variant"
              aria-hidden="true"
            />
          </div>
          <div className="flex items-baseline gap-2">
            <span className="font-tomato-expressive text-3xl tabular-nums text-md-on-surface">
              {formatDurationHm(yearData.avgFocusMinutesPerDay)}
            </span>
            <span className="font-tomato-expressive text-xs text-md-on-surface-variant">
              {t("stats.focus_per_day_avg")}
            </span>
          </div>
          <TimeLineChart
            data={yearData.series}
            goalMinutes={yearData.goalMinutes}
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
          {t("stats.lifetime")}
        </h3>
        <div className="flex items-baseline gap-2">
          <span className="font-tomato-expressive text-3xl tabular-nums text-md-on-surface">
            {formatDurationHm(lifetimeFocusMinutes)}
          </span>
          <span className="font-tomato-expressive text-xs text-md-on-surface-variant">
            {t("stats.total")}
          </span>
        </div>
      </section>
    </div>
  );
}
