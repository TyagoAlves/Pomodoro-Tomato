/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import type { ReactNode } from "react";

interface SegmentedListGroupProps {
  children: ReactNode;
  className?: string;
}

/**
 * Grouped Material 3 Expressive list container with 2dp internal spacing
 * matching Tomato's LazyColumn Arrangement.spacedBy(2.dp).
 */
export function SegmentedListGroup({
  children,
  className = "",
}: SegmentedListGroupProps) {
  return (
    <div className={`flex flex-col gap-[2px] ${className}`}>{children}</div>
  );
}

export interface SegmentedListItemProps {
  index: number;
  count: number;
  title: ReactNode;
  supporting?: ReactNode;
  leading?: ReactNode;
  trailing?: ReactNode;
  selected?: boolean;
  disabled?: boolean;
  onClick?: () => void;
  className?: string;
}

export function getSegmentedRadiusClass(
  index: number,
  count: number,
  selected: boolean
): string {
  if (selected) {
    return "rounded-[28px]";
  }
  if (count <= 1) {
    return "rounded-[18px]";
  }
  if (index === 0) {
    return "rounded-t-[18px] rounded-b-[4px]";
  }
  if (index === count - 1) {
    return "rounded-t-[4px] rounded-b-[18px]";
  }
  return "rounded-[4px]";
}

/**
 * Faithful Material 3 Expressive SegmentedListItem mirroring
 * TomatoShapeDefaults.segmentedListItemShapes and CustomColors.listItemColors.
 */
export function SegmentedListItem({
  index,
  count,
  title,
  supporting,
  leading,
  trailing,
  selected = false,
  disabled = false,
  onClick,
  className = "",
}: SegmentedListItemProps) {
  const radiusClass = getSegmentedRadiusClass(index, count, selected);
  const toneClass = selected
    ? "bg-md-secondary-container text-md-on-secondary-container"
    : "bg-tomato-list-item text-md-on-surface hover:bg-md-surface-container-highest/80";

  const interactive = Boolean(onClick) && !disabled;

  const content = (
    <>
      {leading && (
        <span
          className={`flex shrink-0 items-center justify-center ${
            selected
              ? "text-md-on-secondary-container"
              : "text-md-on-surface-variant"
          }`}
        >
          {leading}
        </span>
      )}
      <span className="min-w-0 flex-1 text-left">
        <span className="font-tomato-expressive block truncate text-[15px] leading-5">
          {title}
        </span>
        {supporting && (
          <span
            className={`font-tomato-regular mt-0.5 block truncate text-xs leading-4 ${
              selected
                ? "text-md-on-secondary-container/85"
                : "text-md-on-surface-variant"
            }`}
          >
            {supporting}
          </span>
        )}
      </span>
      {trailing && (
        <span className="flex shrink-0 items-center text-md-on-surface-variant">
          {trailing}
        </span>
      )}
    </>
  );

  const sharedClasses = `flex w-full items-center gap-4 px-4 py-3.5 transition-all duration-200 ${radiusClass} ${toneClass} ${
    disabled ? "opacity-50 cursor-not-allowed" : ""
  } ${className}`;

  if (interactive) {
    return (
      <button
        type="button"
        onClick={onClick}
        aria-pressed={selected || undefined}
        className={`${sharedClasses} cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-md-primary`}
      >
        {content}
      </button>
    );
  }

  return <div className={sharedClasses}>{content}</div>;
}
