/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import type { LucideIcon } from "lucide-react";

export type MainDestination = "timer" | "stats" | "settings";

export interface ToolbarNavItem {
  id: MainDestination;
  label: string;
  icon: LucideIcon;
}

interface FloatingToolbarProps {
  items: ToolbarNavItem[];
  active: MainDestination;
  onSelect: (id: MainDestination) => void;
  tone?: "focus" | "break";
}

/**
 * Faithful Material 3 Expressive bottom HorizontalFloatingToolbar
 * mirroring shared/.../ui/AppScreen.kt (vibrant container, 56dp CircleShape toggle buttons,
 * adaptive label visibility on >= 600px viewports).
 */
export function FloatingToolbar({
  items,
  active,
  onSelect,
  tone = "focus",
}: FloatingToolbarProps) {
  const containerTone =
    tone === "focus"
      ? "bg-md-primary-container text-md-on-primary-container"
      : "bg-md-tertiary-container text-md-on-tertiary-container";

  const activeButtonTone =
    tone === "focus"
      ? "bg-md-primary text-md-on-primary"
      : "bg-md-tertiary text-md-on-tertiary";

  const inactiveButtonTone =
    tone === "focus"
      ? "text-md-on-primary-container hover:bg-md-primary/10"
      : "text-md-on-tertiary-container hover:bg-md-tertiary/10";

  return (
    <div className="pointer-events-none fixed inset-x-0 bottom-0 z-30 flex justify-center px-4 pb-4 pt-2">
      <nav
        aria-label="Navegação principal"
        className={`pointer-events-auto inline-flex items-center gap-1 rounded-full p-2 shadow-md transition-colors duration-300 ${containerTone}`}
      >
        {items.map(({ id, label, icon: Icon }) => {
          const selected = active === id;
          return (
            <button
              key={id}
              type="button"
              onClick={() => onSelect(id)}
              aria-current={selected ? "page" : undefined}
              title={label}
              className={`flex h-14 items-center justify-center gap-2 rounded-full px-5 transition-all duration-200 focus:outline-none focus-visible:ring-2 focus-visible:ring-md-on-surface ${
                selected ? activeButtonTone : inactiveButtonTone
              }`}
            >
              <Icon className="h-5 w-5 shrink-0" aria-hidden="true" />
              <span
                className={`font-tomato-expressive whitespace-nowrap text-base leading-6 ${
                  selected ? "inline-block" : "hidden min-[600px]:inline-block"
                }`}
              >
                {label}
              </span>
            </button>
          );
        })}
      </nav>
    </div>
  );
}
