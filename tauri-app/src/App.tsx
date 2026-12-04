/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { useEffect } from "react";
import { MainWindow } from "./windows/MainWindow";
import { WidgetPlaceholder } from "./windows/WidgetPlaceholder";
import { resolveWindowRole } from "./windows/windowRegistry";

export function App() {
  const role = resolveWindowRole();

  useEffect(() => {
    document.documentElement.dataset.windowRole = role;
  }, [role]);

  if (role === "pomodoro_widget") {
    return <WidgetPlaceholder />;
  }

  return <MainWindow />;
}

export default App;
