/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { App } from "../App";
import { enUS, parseAppLanguage, ptBR } from "../i18n/translations";

describe("S4.1 Internationalization (en-US & pt-BR)", () => {
  it("keeps 100% key parity and non-empty strings between en-US and pt-BR", () => {
    const enKeys = Object.keys(enUS).sort();
    const ptKeys = Object.keys(ptBR).sort();
    expect(ptKeys).toEqual(enKeys);

    for (const key of enKeys) {
      expect(enUS[key as keyof typeof enUS].trim().length).toBeGreaterThan(0);
      expect(ptBR[key as keyof typeof ptBR].trim().length).toBeGreaterThan(0);
    }
  });

  it("parses supported language preferences safely with en-US default", () => {
    expect(parseAppLanguage("pt-BR")).toBe("pt-BR");
    expect(parseAppLanguage("pt")).toBe("pt-BR");
    expect(parseAppLanguage("en-US")).toBe("en-US");
    expect(parseAppLanguage(undefined)).toBe("en-US");
    expect(parseAppLanguage("fr-FR")).toBe("en-US");
  });

  it("switches UI language live to Português (Brasil) from Settings -> Appearance", () => {
    render(<App />);

    // Open Settings -> Appearance
    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    fireEvent.click(screen.getByRole("button", { name: /Appearance/i }));

    // Select Português (Brasil)
    fireEvent.click(
      screen.getByRole("button", { name: /Português \(Brasil\)/i })
    );

    // Navigation bar and headings update immediately to Portuguese
    expect(
      screen.getByRole("button", { name: "Estatísticas" })
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Configurações" })
    ).toBeInTheDocument();
    expect(document.documentElement.lang).toBe("pt-BR");
  });
});
