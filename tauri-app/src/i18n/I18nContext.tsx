/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import {
  invokeGetAllPreferences,
  invokeSetPreference,
  isTauriRuntime,
  listenPreferencesUpdated,
  PREF_LANGUAGE,
} from "../lib/tauri";
import {
  parseAppLanguage,
  translate,
  type AppLanguage,
  type TranslationKey,
} from "./translations";

interface I18nContextValue {
  language: AppLanguage;
  setLanguage: (lang: AppLanguage) => void;
  t: (key: TranslationKey) => string;
}

const I18nContext = createContext<I18nContextValue>({
  language: "en-US",
  setLanguage: () => {},
  t: (key) => translate("en-US", key),
});

export function I18nProvider({
  initialLanguage = "en-US",
  children,
}: {
  initialLanguage?: AppLanguage;
  children: ReactNode;
}) {
  const [language, setLanguageState] = useState<AppLanguage>(initialLanguage);

  // Sync HTML lang attribute
  useEffect(() => {
    if (typeof document !== "undefined") {
      document.documentElement.lang = language;
    }
  }, [language]);

  // Hydrate persisted language in Tauri and listen for multi-window `preferences:updated` events
  useEffect(() => {
    if (!isTauriRuntime()) return;
    let active = true;
    let unlisten: (() => void) | null = null;

    invokeGetAllPreferences()
      .then((prefs) => {
        if (!active) return;
        if (prefs[PREF_LANGUAGE]) {
          setLanguageState(parseAppLanguage(prefs[PREF_LANGUAGE]));
        }
      })
      .catch(() => {
        // Non-fatal: keep default language
      });

    listenPreferencesUpdated((payload) => {
      if (!active) return;
      if (payload.key === PREF_LANGUAGE) {
        setLanguageState(parseAppLanguage(payload.value));
      }
    })
      .then((fn) => {
        if (!active) {
          fn();
        } else {
          unlisten = fn;
        }
      })
      .catch(() => {
        // Ignore in non-Tauri environments
      });

    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, []);

  const setLanguage = useCallback((next: AppLanguage) => {
    setLanguageState(next);
    if (isTauriRuntime()) {
      void invokeSetPreference(PREF_LANGUAGE, next).catch(() => {
        // Error surfaced by main settings store if needed
      });
    }
  }, []);

  const t = useCallback(
    (key: TranslationKey) => translate(language, key),
    [language]
  );

  const value = useMemo(
    () => ({ language, setLanguage, t }),
    [language, setLanguage, t]
  );

  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useTranslation(): I18nContextValue {
  return useContext(I18nContext);
}
