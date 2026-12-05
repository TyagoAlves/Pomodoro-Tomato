/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { ArrowLeft, BarChart3 } from "lucide-react";
import { DetailPlaceholder } from "../../components/m3/AdaptivePanes";
import { useTranslation } from "../../i18n/I18nContext";
import {
  formatDurationHm,
  PERIOD_SAMPLES,
  YEAR_HEATMAP_SAMPLE,
  type PeriodStatsSample,
  type StatsPeriod,
} from "./sampleData";
import {
  FocusBreakdownBars,
  FocusBreakRatioBar,
  TimeColumnChart,
  TimeLineChart,
} from "./StatsCharts";

interface StatsDetailPaneProps {
  period: StatsPeriod | null;
  periodData?: PeriodStatsSample | null;
  isLive?: boolean;
  onBack: () => void;
}

const HEATMAP_LEVELS = [
  "bg-md-surface-container-highest",
  "bg-md-primary/25",
  "bg-md-primary/50",
  "bg-md-primary/75",
  "bg-md-primary",
];

/**
 * Detail pane mirroring LastWeekScreen.kt, LastMonthScreen.kt, and LastYearScreen.kt.
 */
export function StatsDetailPane({
  period,
  periodData,
  isLive = false,
  onBack,
}: StatsDetailPaneProps) {
  const { t } = useTranslation();
  if (!period) {
    return (
      <DetailPlaceholder
        icon={BarChart3}
        label={t("stats.select_period_placeholder")}
      />
    );
  }

  const sample = periodData ?? PERIOD_SAMPLES[period];
  const periodTitle =
    period === "last_week"
      ? t("stats.last_week")
      : period === "last_month"
        ? t("stats.last_month")
        : t("stats.last_year");

  return (
    <div className="mx-auto flex w-full max-w-2xl flex-col gap-4 px-6 pb-36 pt-5">
      {/* Header */}
      <header className="flex items-center gap-3">
        <button
          type="button"
          onClick={onBack}
          aria-label="Voltar para estatísticas"
          className="flex h-10 w-10 cursor-pointer items-center justify-center rounded-full bg-md-surface-container-high text-md-on-surface min-[840px]:hidden"
        >
          <ArrowLeft className="h-5 w-5" aria-hidden="true" />
        </button>
        <div>
          <h2 className="font-tomato-topbar text-2xl leading-7 text-md-on-surface">
            {periodTitle}
          </h2>
          <p className="font-tomato-regular text-xs text-md-on-surface-variant">
            {isLive ? t("stats.subtitle_live") : t("stats.subtitle_demo")}
          </p>
        </div>
      </header>

      {/* Main Chart Card */}
      <section className="flex flex-col gap-4 rounded-[24px] bg-md-surface-container p-5">
        <div className="flex flex-wrap items-baseline justify-between gap-2">
          <div className="flex items-baseline gap-2">
            <span className="font-tomato-expressive text-4xl tabular-nums text-md-on-surface">
              {formatDurationHm(sample.avgFocusMinutesPerDay)}
            </span>
            <span className="font-tomato-expressive text-xs text-md-on-surface-variant">
              {t("stats.focus_per_day_avg")}
            </span>
          </div>
          <span className="rounded-full bg-md-primary-container px-3 py-1 text-xs font-semibold text-md-on-primary-container">
            {t("stats.goal")}: {formatDurationHm(sample.goalMinutes)}
            {t("stats.per_day")}
          </span>
        </div>

        {period === "last_year" ? (
          <TimeLineChart
            data={sample.series}
            goalMinutes={sample.goalMinutes}
            ariaLabel={`Gráfico detalhado: ${periodTitle}`}
          />
        ) : (
          <TimeColumnChart
            data={sample.series}
            goalMinutes={sample.goalMinutes}
            barVariant={period === "last_week" ? "wide" : "slim"}
            ariaLabel={`Gráfico detalhado: ${periodTitle}`}
          />
        )}
      </section>

      {/* Focus / Break Ratio */}
      <section className="flex flex-col gap-3 rounded-[24px] bg-md-surface-container p-5">
        <h3 className="font-tomato-expressive text-base text-md-on-surface">
          {t("stats.focus_break_ratio")}
        </h3>
        <FocusBreakRatioBar
          focusMinutes={sample.totalFocusMinutes}
          breakMinutes={sample.totalBreakMinutes}
        />
      </section>

      {/* Focus Breakdown by Time of Day */}
      <section className="flex flex-col gap-3 rounded-[24px] bg-md-surface-container p-5">
        <div>
          <h3 className="font-tomato-expressive text-base text-md-on-surface">
            {t("stats.focus_breakdown")}
          </h3>
          <p className="font-tomato-regular text-xs text-md-on-surface-variant">
            {t("stats.daily_avg_time_of_day")}
          </p>
        </div>
        <FocusBreakdownBars buckets={sample.timeOfDay} />
      </section>

      {/* Period-specific section */}
      {period === "last_week" && (
        <section className="flex flex-col gap-3 rounded-[24px] bg-md-surface-container p-5">
          <h3 className="font-tomato-expressive text-base text-md-on-surface">
            {t("stats.focus_history")}
          </h3>
          <div className="grid grid-cols-7 gap-2">
            {sample.series.map((day, i) => (
              <div
                key={`${day.fullLabel}-${i}`}
                className="flex flex-col items-center rounded-2xl bg-tomato-list-item px-2 py-3 text-center"
              >
                <span className="font-tomato-expressive text-xs text-md-on-surface-variant">
                  {day.label}
                </span>
                <span className="font-tomato-expressive mt-1 text-xs tabular-nums text-md-primary">
                  {formatDurationHm(day.minutes)}
                </span>
              </div>
            ))}
          </div>
        </section>
      )}

      {period === "last_month" && (
        <section className="flex flex-col gap-3 rounded-[24px] bg-md-surface-container p-5">
          <h3 className="font-tomato-expressive text-base text-md-on-surface">
            {t("stats.focus_calendar_30d")}
          </h3>
          <div className="grid grid-cols-7 gap-1.5">
            {sample.series.map((day, idx) => {
              const level = Math.min(
                4,
                Math.floor((day.minutes / 480) * 4) + (day.minutes > 0 ? 1 : 0)
              );
              return (
                <div
                  key={day.fullLabel}
                  title={`${day.fullLabel}: ${formatDurationHm(day.minutes)}`}
                  className={`flex h-9 items-center justify-center rounded-xl text-xs font-semibold tabular-nums ${
                    HEATMAP_LEVELS[level]
                  } ${level >= 3 ? "text-md-on-primary" : "text-md-on-surface"}`}
                >
                  {idx + 1}
                </div>
              );
            })}
          </div>
        </section>
      )}

      {period === "last_year" && (
        <section className="flex flex-col gap-3 rounded-[24px] bg-md-surface-container p-5">
          <h3 className="font-tomato-expressive text-base text-md-on-surface">
            Activity heatmap
          </h3>
          <div className="flex gap-1 overflow-x-auto pb-1">
            {YEAR_HEATMAP_SAMPLE.map((week, wIdx) => (
              <div key={wIdx} className="flex flex-col gap-1">
                {week.map((level, dIdx) => (
                  <span
                    key={`${wIdx}-${dIdx}`}
                    className={`h-3.5 w-3.5 rounded-[4px] ${HEATMAP_LEVELS[level]}`}
                  />
                ))}
              </div>
            ))}
          </div>
        </section>
      )}
    </div>
  );
}
