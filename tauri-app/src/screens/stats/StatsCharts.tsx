/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { useState } from "react";
import { useTranslation } from "../../i18n/I18nContext";
import {
  formatDurationHm,
  type ChartPoint,
  type TimeOfDayBucket,
} from "./sampleData";

interface TimeColumnChartProps {
  data: ChartPoint[];
  goalMinutes: number;
  compact?: boolean;
  barVariant?: "wide" | "slim";
  ariaLabel: string;
}

/**
 * Material 3 Expressive rounded pill-column chart mirroring Tomato's TimeColumnChart.kt:
 * - Full pill-shaped columns in md-primary
 * - Clean Y-axis ticks (0h, 3h, 6h, 9h)
 * - Dashed horizontal daily goal reference line
 * - Interactive hover marker/tooltip
 */
export function TimeColumnChart({
  data,
  goalMinutes,
  compact = false,
  barVariant = "wide",
  ariaLabel,
}: TimeColumnChartProps) {
  const [hoveredIdx, setHoveredIdx] = useState<number | null>(null);

  const maxMinutes = Math.max(
    540, // 9h baseline like Tomato screenshot
    goalMinutes + 60,
    ...data.map((d) => d.minutes)
  );
  const yCeiling = Math.ceil(maxMinutes / 180) * 180; // multiples of 3h
  const ticks = [0, yCeiling / 3, (2 * yCeiling) / 3, yCeiling];

  const width = 360;
  const height = compact ? 158 : 210;
  const padLeft = 32;
  const padRight = 12;
  const padTop = 14;
  const padBottom = 24;
  const plotW = width - padLeft - padRight;
  const plotH = height - padTop - padBottom;

  const step = plotW / data.length;
  const barWidth =
    barVariant === "wide"
      ? Math.min(34, step * 0.78)
      : Math.max(4.5, Math.min(8, step * 0.62));
  const barRadius = barWidth / 2;

  const goalY = padTop + plotH * (1 - goalMinutes / yCeiling);
  const hovered = hoveredIdx !== null ? data[hoveredIdx] : null;

  return (
    <div className="relative w-full select-none">
      {hovered && (
        <div className="pointer-events-none absolute right-2 top-0 z-10 rounded-full bg-md-inverse-surface px-3 py-1 text-[11px] font-medium text-md-inverse-on-surface shadow-sm">
          {hovered.fullLabel}:{" "}
          <span className="font-tomato-expressive">
            {formatDurationHm(hovered.minutes)}
          </span>
        </div>
      )}

      <svg
        viewBox={`0 0 ${width} ${height}`}
        className="h-auto w-full overflow-visible"
        role="img"
        aria-label={ariaLabel}
        onMouseLeave={() => setHoveredIdx(null)}
      >
        {/* Y-axis labels */}
        {ticks.map((val) => {
          const y = padTop + plotH * (1 - val / yCeiling);
          return (
            <text
              key={val}
              x={padLeft - 8}
              y={y + 3.5}
              textAnchor="end"
              className="fill-md-on-surface-variant text-[10px]"
            >
              {`${Math.round(val / 60)}h`}
            </text>
          );
        })}

        {/* Dashed daily goal line */}
        <line
          x1={padLeft}
          x2={width - padRight}
          y1={goalY}
          y2={goalY}
          stroke="var(--md-primary)"
          strokeOpacity="0.45"
          strokeWidth="1.25"
          strokeDasharray="4 4"
        />

        {/* Pill-shaped columns */}
        {data.map((point, idx) => {
          const barH = Math.max(barWidth, (point.minutes / yCeiling) * plotH);
          const x = padLeft + idx * step + (step - barWidth) / 2;
          const y = padTop + plotH - barH;
          const isHovered = hoveredIdx === idx;

          return (
            <g
              key={`${point.fullLabel}-${idx}`}
              onMouseEnter={() => setHoveredIdx(idx)}
              className="cursor-pointer"
            >
              {/* Transparent hit target */}
              <rect
                x={padLeft + idx * step}
                y={padTop}
                width={step}
                height={plotH}
                fill="transparent"
              />
              <rect
                x={x}
                y={y}
                width={barWidth}
                height={barH}
                rx={barRadius}
                ry={barRadius}
                fill="var(--md-primary)"
                fillOpacity={
                  hoveredIdx === null ? 1 : isHovered ? 1 : 0.48
                }
                className="transition-opacity duration-150"
              />
              {point.label && (
                <text
                  x={padLeft + idx * step + step / 2}
                  y={height - 6}
                  textAnchor="middle"
                  className="fill-md-on-surface-variant text-[10px] font-medium"
                >
                  {point.label}
                </text>
              )}
            </g>
          );
        })}
      </svg>
    </div>
  );
}

interface TimeLineChartProps {
  data: ChartPoint[];
  goalMinutes: number;
  compact?: boolean;
  ariaLabel: string;
}

/**
 * Material 3 Expressive smooth bezier line chart mirroring Tomato's TimeLineChart.kt.
 */
export function TimeLineChart({
  data,
  goalMinutes,
  compact = false,
  ariaLabel,
}: TimeLineChartProps) {
  const [hoveredIdx, setHoveredIdx] = useState<number | null>(null);

  const maxMinutes = Math.max(
    420,
    goalMinutes + 60,
    ...data.map((d) => d.minutes)
  );
  const yCeiling = Math.ceil(maxMinutes / 180) * 180;
  const ticks = [0, yCeiling / 3, (2 * yCeiling) / 3, yCeiling];

  const width = 360;
  const height = compact ? 150 : 200;
  const padLeft = 32;
  const padRight = 14;
  const padTop = 16;
  const padBottom = 24;
  const plotW = width - padLeft - padRight;
  const plotH = height - padTop - padBottom;

  const coords = data.map((point, idx) => {
    const x =
      padLeft + (data.length > 1 ? (idx / (data.length - 1)) * plotW : plotW / 2);
    const y = padTop + plotH * (1 - point.minutes / yCeiling);
    return { x, y, point };
  });

  // Smooth cubic bezier path
  const linePath = coords.reduce((acc, curr, idx) => {
    if (idx === 0) return `M ${curr.x.toFixed(2)} ${curr.y.toFixed(2)}`;
    const prev = coords[idx - 1];
    const cpX = ((prev.x + curr.x) / 2).toFixed(2);
    return `${acc} C ${cpX} ${prev.y.toFixed(2)}, ${cpX} ${curr.y.toFixed(2)}, ${curr.x.toFixed(2)} ${curr.y.toFixed(2)}`;
  }, "");

  const areaPath =
    coords.length > 0
      ? `${linePath} L ${coords[coords.length - 1].x.toFixed(2)} ${(padTop + plotH).toFixed(2)} L ${coords[0].x.toFixed(2)} ${(padTop + plotH).toFixed(2)} Z`
      : "";

  const goalY = padTop + plotH * (1 - goalMinutes / yCeiling);
  const hovered = hoveredIdx !== null ? coords[hoveredIdx] : null;
  const gradientId = compact ? "tomatoLineGradCompact" : "tomatoLineGradFull";

  return (
    <div className="relative w-full select-none">
      {hovered && (
        <div className="pointer-events-none absolute right-2 top-0 z-10 rounded-full bg-md-inverse-surface px-3 py-1 text-[11px] font-medium text-md-inverse-on-surface shadow-sm">
          {hovered.point.fullLabel}:{" "}
          <span className="font-tomato-expressive">
            {formatDurationHm(hovered.point.minutes)}
          </span>
        </div>
      )}

      <svg
        viewBox={`0 0 ${width} ${height}`}
        className="h-auto w-full overflow-visible"
        role="img"
        aria-label={ariaLabel}
        onMouseLeave={() => setHoveredIdx(null)}
      >
        <defs>
          <linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="var(--md-primary)" stopOpacity="0.30" />
            <stop offset="100%" stopColor="var(--md-primary)" stopOpacity="0.02" />
          </linearGradient>
        </defs>

        {ticks.map((val) => {
          const y = padTop + plotH * (1 - val / yCeiling);
          return (
            <text
              key={val}
              x={padLeft - 8}
              y={y + 3.5}
              textAnchor="end"
              className="fill-md-on-surface-variant text-[10px]"
            >
              {`${Math.round(val / 60)}h`}
            </text>
          );
        })}

        <line
          x1={padLeft}
          x2={width - padRight}
          y1={goalY}
          y2={goalY}
          stroke="var(--md-primary)"
          strokeOpacity="0.4"
          strokeWidth="1.25"
          strokeDasharray="4 4"
        />

        {areaPath && <path d={areaPath} fill={`url(#${gradientId})`} />}
        {linePath && (
          <path
            d={linePath}
            fill="none"
            stroke="var(--md-primary)"
            strokeWidth="3"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        )}

        {coords.map(({ x, y, point }, idx) => {
          const isHovered = hoveredIdx === idx;
          return (
            <g
              key={point.fullLabel}
              onMouseEnter={() => setHoveredIdx(idx)}
              className="cursor-pointer"
            >
              <circle cx={x} cy={y} r={12} fill="transparent" />
              {isHovered && (
                <circle
                  cx={x}
                  cy={y}
                  r={5}
                  fill="var(--md-primary)"
                  stroke="var(--md-surface)"
                  strokeWidth="2.5"
                />
              )}
              {idx % 2 === 0 && (
                <text
                  x={x}
                  y={height - 6}
                  textAnchor="middle"
                  className="fill-md-on-surface-variant text-[10px] font-medium"
                >
                  {point.label}
                </text>
              )}
            </g>
          );
        })}
      </svg>
    </div>
  );
}

interface FocusBreakRatioBarProps {
  focusMinutes: number;
  breakMinutes: number;
}

/**
 * Mirrors FocusBreakRatioVisualization / HorizontalStackedBar.kt.
 */
export function FocusBreakRatioBar({
  focusMinutes,
  breakMinutes,
}: FocusBreakRatioBarProps) {
  const { t } = useTranslation();
  const total = Math.max(1, focusMinutes + breakMinutes);
  const focusPct = Math.round((focusMinutes / total) * 100);
  const breakPct = 100 - focusPct;

  return (
    <div className="space-y-2.5">
      <div className="flex h-7 w-full gap-1.5">
        <div
          style={{ width: `${focusPct}%` }}
          className="flex items-center justify-center rounded-full bg-md-primary text-xs font-semibold text-md-on-primary transition-all"
        >
          {focusPct}%
        </div>
        <div
          style={{ width: `${breakPct}%` }}
          className="flex items-center justify-center rounded-full bg-md-tertiary text-xs font-semibold text-md-on-tertiary transition-all"
        >
          {breakPct}%
        </div>
      </div>

      <div className="flex items-center justify-between text-xs text-md-on-surface-variant">
        <span className="flex items-center gap-1.5">
          <span className="h-2.5 w-2.5 rounded-full bg-md-primary" />
          {t("stats.focus")} ·{" "}
          <strong className="text-md-on-surface">
            {formatDurationHm(focusMinutes)}
          </strong>
        </span>
        <span className="flex items-center gap-1.5">
          <span className="h-2.5 w-2.5 rounded-full bg-md-tertiary" />
          {t("stats.break")} ·{" "}
          <strong className="text-md-on-surface">
            {formatDurationHm(breakMinutes)}
          </strong>
        </span>
      </div>
    </div>
  );
}

interface FocusBreakdownBarsProps {
  buckets: TimeOfDayBucket[];
}

/**
 * Mirrors FocusBreakdownChart.kt (4 time-of-day buckets).
 */
export function FocusBreakdownBars({ buckets }: FocusBreakdownBarsProps) {
  const { t } = useTranslation();
  const max = Math.max(1, ...buckets.map((b) => b.minutes));

  const translateBucketLabel = (label: string) => {
    switch (label.toLowerCase()) {
      case "morning":
        return t("stats.bucket.morning");
      case "afternoon":
        return t("stats.bucket.afternoon");
      case "evening":
        return t("stats.bucket.evening");
      case "night":
        return t("stats.bucket.night");
      default:
        return label;
    }
  };

  return (
    <div className="space-y-3">
      {buckets.map((bucket) => {
        const pct = Math.max(6, Math.round((bucket.minutes / max) * 100));
        return (
          <div key={bucket.label} className="space-y-1">
            <div className="flex items-baseline justify-between text-xs">
              <span className="font-tomato-expressive text-md-on-surface">
                {translateBucketLabel(bucket.label)}{" "}
                <span className="font-tomato-regular text-md-on-surface-variant">
                  ({bucket.range})
                </span>
              </span>
              <span className="font-tomato-expressive tabular-nums text-md-primary">
                {formatDurationHm(bucket.minutes)}
              </span>
            </div>
            <div className="h-3 w-full overflow-hidden rounded-full bg-md-surface-container-highest">
              <div
                style={{ width: `${pct}%` }}
                className="h-full rounded-full bg-md-primary transition-all duration-300"
              />
            </div>
          </div>
        );
      })}
    </div>
  );
}
