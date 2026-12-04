/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { useMemo } from "react";
import type { TimerMode } from "./types";

interface TimerProgressIndicatorProps {
  mode: TimerMode;
  /** 0..1 elapsed progress */
  progress: number;
  running: boolean;
}

const VIEWBOX_SIZE = 320;
const CENTER = VIEWBOX_SIZE / 2;
const STROKE_WIDTH = 16;
const BASE_RADIUS = 138;
const GAP_PX = 8;

/**
 * Generates an SVG path for a circular arc from startAngleDeg to endAngleDeg
 * (0 deg = 12 o'clock, clockwise), optionally modulated with a Material 3 Expressive
 * sinusoidal wave (used in Short Break / Long Break like CircularWavyProgressIndicator).
 */
function buildArcPath(
  startDeg: number,
  endDeg: number,
  wavy: boolean,
  amplitude = 4.2,
  cycles = 14
): string {
  const sweep = endDeg - startDeg;
  if (sweep <= 0.1) return "";

  const steps = Math.max(24, Math.ceil((sweep / 360) * (wavy ? 240 : 96)));
  const points: string[] = [];

  for (let i = 0; i <= steps; i++) {
    const t = i / steps;
    const deg = startDeg + sweep * t;
    const rad = ((deg - 90) * Math.PI) / 180;
    const waveOffset = wavy ? Math.sin(rad * cycles) * amplitude : 0;
    const r = BASE_RADIUS + waveOffset;
    const x = CENTER + r * Math.cos(rad);
    const y = CENTER + r * Math.sin(rad);
    points.push(`${i === 0 ? "M" : "L"} ${x.toFixed(2)} ${y.toFixed(2)}`);
  }

  return points.join(" ");
}

/**
 * Faithful Material 3 Expressive TimerProgressIndicator mirroring
 * shared/.../ui/timerScreen/TimerProgressIndicator.kt:
 * - 16dp stroke width, rounded caps, 8dp gap between active arc and track
 * - Smooth circular ring in Focus mode (primary on secondaryContainer)
 * - Wavy circular ring in Break modes (tertiary on tertiaryContainer)
 */
export function TimerProgressIndicator({
  mode,
  progress,
  running,
}: TimerProgressIndicatorProps) {
  const clamped = Math.max(0, Math.min(1, progress));
  const isFocus = mode === "focus";
  const wavy = !isFocus;

  const { activePath, trackPath } = useMemo(() => {
    const circumference = 2 * Math.PI * BASE_RADIUS;
    // Account for rounded cap radius (STROKE_WIDTH / 2) + explicit 8px gap
    const gapDeg = (((STROKE_WIDTH + GAP_PX) / circumference) * 360) / 1;

    if (clamped <= 0.001) {
      return {
        activePath: "",
        trackPath: buildArcPath(0, 359.9, wavy),
      };
    }

    if (clamped >= 0.999) {
      return {
        activePath: buildArcPath(0, 359.9, wavy),
        trackPath: "",
      };
    }

    const activeEnd = clamped * 360;
    const trackStart = Math.min(359.9, activeEnd + gapDeg);
    const trackEnd = Math.max(trackStart, 360 - gapDeg);

    return {
      activePath: buildArcPath(0, activeEnd, wavy),
      trackPath:
        trackEnd > trackStart + 1
          ? buildArcPath(trackStart, trackEnd, wavy)
          : "",
    };
  }, [clamped, wavy]);

  const activeColor = isFocus
    ? "var(--md-primary)"
    : "var(--md-tertiary)";
  const trackColor = isFocus
    ? "var(--md-secondary-container)"
    : "var(--md-tertiary-container)";

  return (
    <svg
      viewBox={`0 0 ${VIEWBOX_SIZE} ${VIEWBOX_SIZE}`}
      className={`h-full w-full overflow-visible transition-transform duration-500 ${
        wavy && running ? "animate-[spin_28s_linear_infinite]" : ""
      }`}
      role="img"
      aria-label={
        isFocus
          ? "Indicador circular de progresso de foco"
          : "Indicador ondulado de progresso de pausa"
      }
      data-indicator-style={wavy ? "wavy" : "circular"}
    >
      {trackPath && (
        <path
          d={trackPath}
          fill="none"
          stroke={trackColor}
          strokeWidth={STROKE_WIDTH}
          strokeLinecap="round"
          className="transition-colors duration-300"
        />
      )}
      {activePath && (
        <path
          d={activePath}
          fill="none"
          stroke={activeColor}
          strokeWidth={STROKE_WIDTH}
          strokeLinecap="round"
          className="transition-colors duration-300"
        />
      )}
    </svg>
  );
}
