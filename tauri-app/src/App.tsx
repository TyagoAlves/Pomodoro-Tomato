/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { useEffect } from "react";
import { I18nProvider } from "./i18n/I18nContext";
import { MainWindow } from "./windows/MainWindow";
import { WidgetWindow } from "./windows/WidgetWindow";
import { resolveWindowRole } from "./windows/windowRegistry";

export function App() {
  const role = resolveWindowRole();

  useEffect(() => {
    document.documentElement.dataset.windowRole = role;
  }, [role]);

  return (
    <I18nProvider>
      {role === "pomodoro_widget" ? <WidgetWindow /> : <MainWindow />}
    </I18nProvider>
  );
}

export default App;
