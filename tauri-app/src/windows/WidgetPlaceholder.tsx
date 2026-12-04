/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

export function WidgetPlaceholder() {
  return (
    <main className="flex h-full w-full items-center justify-center bg-transparent p-3">
      <div className="rounded-[28px] border border-md-outline-variant/60 bg-md-surface-container/90 px-6 py-4 text-center shadow-lg backdrop-blur-md">
        <p className="text-xs font-semibold uppercase tracking-widest text-md-primary">
          Tomato Widget
        </p>
        <p className="mt-1 text-3xl font-bold tabular-nums text-md-on-surface">
          25:00
        </p>
        <p className="mt-1 text-xs text-md-on-surface-variant">
          Janela independente reservada para a próxima fase
        </p>
      </div>
    </main>
  );
}
