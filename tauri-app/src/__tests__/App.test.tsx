/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { App } from "../App";
import { getSegmentedRadiusClass } from "../components/m3/SegmentedList";

describe("Tomato Tauri S2 Complete Suite (S2.1 - S2.4)", () => {
  it("renders the bottom FloatingToolbar with the 3 original Tomato tabs", async () => {
    render(<App />);

    const nav = screen.getByRole("navigation", { name: "Navegação principal" });
    expect(nav).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Timer" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Stats" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Settings" })).toBeInTheDocument();

    await waitFor(() => {
      expect(screen.getAllByText("25:00").length).toBeGreaterThanOrEqual(1);
    });
  });

  it("renders the complete Timer controls, circular Focus ring, and 4-cycle Up next pane", async () => {
    render(<App />);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Play" })).toBeInTheDocument();
    });
    expect(screen.getByRole("button", { name: "Restart" })).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Skip to next" })
    ).toBeInTheDocument();

    const indicator = screen.getByRole("img", {
      name: /Indicador circular de progresso de foco/i,
    });
    expect(indicator).toHaveAttribute("data-indicator-style", "circular");

    expect(screen.getAllByText("Focus").length).toBeGreaterThanOrEqual(4);
    expect(screen.getAllByText("Long break").length).toBeGreaterThanOrEqual(1);
  });

  it("toggles Play/Pause, switches to wavy indicator on Skip to Break, and supports Reset/Undo", async () => {
    render(<App />);

    fireEvent.click(screen.getByRole("button", { name: "Play" }));
    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Pause" })).toBeInTheDocument();
      expect(screen.getByRole("heading", { name: "Focus" })).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole("button", { name: "Skip to next" }));
    await waitFor(() => {
      expect(
        screen.getByRole("heading", { name: "Short break" })
      ).toBeInTheDocument();
      const wavy = screen.getByRole("img", {
        name: /Indicador ondulado de progresso de pausa/i,
      });
      expect(wavy).toHaveAttribute("data-indicator-style", "wavy");
    });

    fireEvent.click(screen.getByRole("button", { name: "Restart" }));
    await waitFor(() => {
      expect(screen.getByText("Timer reset")).toBeInTheDocument();
      expect(
        screen.getByRole("heading", { name: "Tomato" })
      ).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole("button", { name: "Undo" }));
    await waitFor(() => {
      expect(
        screen.getByRole("heading", { name: "Short break" })
      ).toBeInTheDocument();
    });
  });

  it("switches topics via the TopAppBar topic selector menu", async () => {
    render(<App />);

    fireEvent.click(screen.getByRole("button", { name: "Selecionar tópico" }));
    fireEvent.click(screen.getByRole("menuitemradio", { name: "Coding" }));

    await waitFor(() => {
      expect(screen.getByText("Coding")).toBeInTheDocument();
      expect(screen.getAllByText("50:00").length).toBeGreaterThanOrEqual(1);
    });
  });

  it("renders the complete Stats screen with Today, Weekly/Monthly/Yearly charts, Lifetime, and detail switching", async () => {
    render(<App />);

    fireEvent.click(screen.getByRole("button", { name: "Stats" }));

    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Stats" })).toBeInTheDocument();
      expect(screen.getByText("Today")).toBeInTheDocument();
      expect(screen.getByText("7h 13m")).toBeInTheDocument();
      expect(screen.getByText("1h 26m")).toBeInTheDocument();
      expect(screen.getByText("Lifetime")).toBeInTheDocument();
      expect(screen.getByText("412h 35m")).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole("button", { name: /Last month/i }));
    await waitFor(() => {
      expect(screen.getByText("Focus calendar (30 days)")).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole("button", { name: /Last year/i }));
    await waitFor(() => {
      expect(screen.getByText("Activity heatmap")).toBeInTheDocument();
    });
  });

  it("navigates through all 7 Settings sections (Timer, Topics, Alarm, Appearance, Backup, About, Advanced)", async () => {
    render(<App />);

    fireEvent.click(screen.getByRole("button", { name: "Settings" }));

    // Timer settings (default section)
    await waitFor(() => {
      expect(screen.getByText("Session durations")).toBeInTheDocument();
    });

    // Topics settings + add new local topic
    fireEvent.click(screen.getByRole("button", { name: /^Topics/i }));
    const input = screen.getByLabelText("New topic name");
    fireEvent.change(input, { target: { value: "Writing" } });
    fireEvent.click(screen.getByRole("button", { name: /Add/i }));
    await waitFor(() => {
      expect(screen.getByText("Writing")).toBeInTheDocument();
    });

    // Alarm settings
    fireEvent.click(screen.getByRole("button", { name: /^Alarm/i }));
    await waitFor(() => {
      expect(screen.getByText("Soft Chime")).toBeInTheDocument();
    });

    // Appearance settings (Light / Dark / AMOLED)
    fireEvent.click(screen.getByRole("button", { name: /^Appearance/i }));
    fireEvent.click(screen.getByRole("button", { name: /Black \(AMOLED\)/i }));
    await waitFor(() => {
      expect(document.documentElement.classList.contains("dark")).toBe(true);
      expect(document.documentElement.classList.contains("amoled")).toBe(true);
    });
    fireEvent.click(screen.getByRole("button", { name: /Light/i }));
    await waitFor(() => {
      expect(document.documentElement.classList.contains("dark")).toBe(false);
    });

    // Backup & Restore
    fireEvent.click(
      screen.getByRole("button", { name: /Backup and restore/i })
    );
    await waitFor(() => {
      expect(screen.getByText("Backup data")).toBeInTheDocument();
      expect(screen.getByText("Restore data")).toBeInTheDocument();
    });

    // About (GPL-3.0 + Nishant Mishra)
    fireEvent.click(screen.getByRole("button", { name: /^About/i }));
    await waitFor(() => {
      expect(
        screen.getAllByText(/GPL-3\.0-or-later/i).length
      ).toBeGreaterThanOrEqual(1);
      expect(screen.getByText(/Nishant Mishra/i)).toBeInTheDocument();
    });

    // Advanced (S1 multi-window IPC)
    fireEvent.click(screen.getByRole("button", { name: /^Advanced/i }));
    await waitFor(() => {
      expect(screen.getByText(/Tomato Widget \(widget\)/i)).toBeInTheDocument();
      expect(screen.getByText(/Click-through/i)).toBeInTheDocument();
      expect(screen.getByText(/OBS Independente/i)).toBeInTheDocument();
    });
  });

  it("applies Material 3 Expressive segmented corner radii correctly", () => {
    expect(getSegmentedRadiusClass(0, 1, false)).toBe("rounded-[18px]");
    expect(getSegmentedRadiusClass(0, 3, false)).toBe(
      "rounded-t-[18px] rounded-b-[4px]"
    );
    expect(getSegmentedRadiusClass(1, 3, false)).toBe("rounded-[4px]");
    expect(getSegmentedRadiusClass(2, 3, false)).toBe(
      "rounded-t-[4px] rounded-b-[18px]"
    );
    expect(getSegmentedRadiusClass(1, 3, true)).toBe("rounded-[28px]");
  });
});
