/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { I18nProvider } from "../i18n/I18nContext";
import { WidgetWindow } from "../windows/WidgetWindow";

describe("S4.2 Floating Transparent WidgetWindow", () => {
  it("renders in Edit Mode with Portuguese labels and switches cleanly to OBS Presentation Mode", () => {
    render(
      <I18nProvider initialLanguage="pt-BR">
        <WidgetWindow />
      </I18nProvider>
    );

    expect(screen.getByText("Modo Edição")).toBeInTheDocument();
    expect(screen.getByText("25:00")).toBeInTheDocument();
    expect(screen.getByText("Foco")).toBeInTheDocument();

    // Switch to OBS Presentation Mode
    fireEvent.click(screen.getByRole("button", { name: /OBS/i }));
    expect(screen.queryByText("Modo Edição")).not.toBeInTheDocument();
    expect(screen.getByText("25:00")).toBeInTheDocument();
  });
});
