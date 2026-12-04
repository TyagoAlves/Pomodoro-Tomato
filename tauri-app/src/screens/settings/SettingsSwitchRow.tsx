/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import type { ReactNode } from "react";
import { Check } from "lucide-react";
import { SegmentedListItem } from "../../components/m3/SegmentedList";

interface SettingsSwitchRowProps {
  index: number;
  count: number;
  title: string;
  supporting?: string;
  leading?: ReactNode;
  checked: boolean;
  onChange: (checked: boolean) => void;
}

/**
 * Mirrors SettingsSwitchItem.kt with Material 3 Expressive Switch
 * (checked thumb displays a crisp Check icon).
 */
export function SettingsSwitchRow({
  index,
  count,
  title,
  supporting,
  leading,
  checked,
  onChange,
}: SettingsSwitchRowProps) {
  return (
    <SegmentedListItem
      index={index}
      count={count}
      title={title}
      supporting={supporting}
      leading={leading}
      onClick={() => onChange(!checked)}
      trailing={
        <span
          role="switch"
          aria-checked={checked}
          className={`relative inline-flex h-8 w-[52px] shrink-0 items-center rounded-full border-2 transition-colors duration-200 ${
            checked
              ? "border-md-primary bg-md-primary"
              : "border-md-outline bg-md-surface-container-highest"
          }`}
        >
          <span
            className={`flex items-center justify-center rounded-full transition-all duration-200 ${
              checked
                ? "h-6 w-6 translate-x-[22px] bg-md-on-primary text-md-primary"
                : "h-4 w-4 translate-x-1 bg-md-outline text-transparent"
            }`}
          >
            {checked && <Check className="h-3.5 w-3.5 stroke-[3]" aria-hidden="true" />}
          </span>
        </span>
      }
    />
  );
}
