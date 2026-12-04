/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { useState } from "react";
import { ListDetailLayout } from "../../components/m3/AdaptivePanes";
import type { StatsPeriod } from "./sampleData";
import { StatsDetailPane } from "./StatsDetailPane";
import { StatsMainPane } from "./StatsMainPane";

export function StatsScreen() {
  const [selectedPeriod, setSelectedPeriod] = useState<StatsPeriod | null>(
    "last_week"
  );

  return (
    <ListDetailLayout
      hasActiveDetail={selectedPeriod !== null}
      list={
        <StatsMainPane
          selectedPeriod={selectedPeriod}
          onSelectPeriod={setSelectedPeriod}
        />
      }
      detail={
        <StatsDetailPane
          period={selectedPeriod}
          onBack={() => setSelectedPeriod(null)}
        />
      }
    />
  );
}
