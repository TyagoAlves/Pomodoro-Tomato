/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { useEffect, useState } from "react";
import { Eye, Monitor, Move, PictureInPicture2, RotateCcw } from "lucide-react";
import { useTranslation } from "../../i18n/I18nContext";
import {
  DEFAULT_WIDGET_SETTINGS,
  invokeCloseWidget,
  invokeGetWidgetSettings,
  invokeListMonitors,
  invokeOpenWidget,
  invokeResetWidgetPosition,
  invokeUpdateWidgetSettings,
  isTauriRuntime,
  listenWidgetSettingsUpdated,
  type MonitorInfo,
  type WidgetMode,
  type WidgetPositionPreset,
  type WidgetSettingsRecord,
  type WidgetSizePreset,
} from "../../lib/tauri";

export function WidgetControlCard() {
  const { t } = useTranslation();
  const [settings, setSettings] = useState<WidgetSettingsRecord>(
    DEFAULT_WIDGET_SETTINGS
  );
  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;

    Promise.all([invokeGetWidgetSettings(), invokeListMonitors()])
      .then(([s, mons]) => {
        if (!active) return;
        setSettings(s);
        setMonitors(mons);
      })
      .catch(() => {});

    if (isTauriRuntime()) {
      listenWidgetSettingsUpdated((s) => {
        if (active) setSettings(s);
      })
        .then((fn) => {
          if (!active) fn();
          else unlisten = fn;
        })
        .catch(() => {});
    }

    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, []);

  const applyPatch = (patch: Partial<WidgetSettingsRecord>) => {
    setError(null);
    const next: WidgetSettingsRecord = { ...settings, ...patch };
    setSettings(next);
    void invokeUpdateWidgetSettings(next)
      .then(setSettings)
      .catch((err) => setError(String(err)));
  };

  const handleToggleVisible = () => {
    setError(null);
    const op = settings.visible ? invokeCloseWidget() : invokeOpenWidget();
    void op.then(setSettings).catch((err) => setError(String(err)));
  };

  const handleChangeMode = (mode: WidgetMode) => {
    applyPatch({
      mode,
      clickThrough: mode === "presentation",
    });
  };

  const handleResetPosition = () => {
    setError(null);
    void invokeResetWidgetPosition()
      .then(setSettings)
      .catch((err) => setError(String(err)));
  };

  const sizeOptions: { id: WidgetSizePreset; label: string }[] = [
    { id: "small", label: t("widget.size.small") },
    { id: "medium", label: t("widget.size.medium") },
    { id: "large", label: t("widget.size.large") },
  ];

  const positionOptions: { id: WidgetPositionPreset; label: string }[] = [
    { id: "top_right", label: t("widget.position.top_right") },
    { id: "top_left", label: t("widget.position.top_left") },
    { id: "bottom_right", label: t("widget.position.bottom_right") },
    { id: "bottom_left", label: t("widget.position.bottom_left") },
  ];

  return (
    <section className="space-y-3 rounded-[24px] bg-md-surface-container p-4">
      <div className="flex items-center justify-between gap-2 px-1">
        <div className="flex items-center gap-2">
          <PictureInPicture2
            className="h-4 w-4 text-md-primary"
            aria-hidden="true"
          />
          <div>
            <h3 className="font-tomato-expressive text-sm text-md-on-surface">
              {t("widget.title")}
            </h3>
            <p className="font-tomato-regular text-xs text-md-on-surface-variant">
              {t("widget.subtitle")}
            </p>
          </div>
        </div>
        <button
          type="button"
          onClick={handleToggleVisible}
          className={`font-tomato-expressive cursor-pointer rounded-full px-3.5 py-1.5 text-xs transition-transform active:scale-95 ${
            settings.visible
              ? "bg-md-error-container text-md-on-error-container"
              : "bg-md-primary text-md-on-primary"
          }`}
        >
          {settings.visible ? t("widget.close") : t("widget.open")}
        </button>
      </div>

      {error && (
        <p className="font-tomato-regular rounded-xl bg-md-error-container px-3 py-2 text-xs text-md-on-error-container">
          {error}
        </p>
      )}

      {/* Mode Switcher: Edit Mode vs OBS Presentation Mode */}
      <div className="grid grid-cols-2 gap-2">
        <button
          type="button"
          onClick={() => handleChangeMode("edit")}
          aria-pressed={settings.mode === "edit"}
          className={`font-tomato-expressive flex cursor-pointer items-center justify-center gap-1.5 rounded-2xl px-3 py-2.5 text-xs transition-all ${
            settings.mode === "edit"
              ? "bg-md-secondary-container text-md-on-secondary-container ring-2 ring-md-primary"
              : "bg-tomato-list-item text-md-on-surface hover:bg-md-surface-container-highest"
          }`}
        >
          <Move className="h-3.5 w-3.5" aria-hidden="true" />
          <span>{t("widget.edit_mode")}</span>
        </button>
        <button
          type="button"
          onClick={() => handleChangeMode("presentation")}
          aria-pressed={settings.mode === "presentation"}
          className={`font-tomato-expressive flex cursor-pointer items-center justify-center gap-1.5 rounded-2xl px-3 py-2.5 text-xs transition-all ${
            settings.mode === "presentation"
              ? "bg-md-secondary-container text-md-on-secondary-container ring-2 ring-md-primary"
              : "bg-tomato-list-item text-md-on-surface hover:bg-md-surface-container-highest"
          }`}
        >
          <Eye className="h-3.5 w-3.5" aria-hidden="true" />
          <span>{t("widget.presentation_mode")}</span>
        </button>
      </div>

      <p className="font-tomato-regular px-1 text-[11px] text-md-on-surface-variant">
        {t("widget.obs_tip")}
      </p>

      {/* Size presets */}
      <div className="space-y-1.5">
        <span className="font-tomato-expressive px-1 text-xs text-md-on-surface-variant">
          {t("widget.size")}
        </span>
        <div className="grid grid-cols-3 gap-1.5">
          {sizeOptions.map((opt) => (
            <button
              key={opt.id}
              type="button"
              onClick={() => applyPatch({ sizePreset: opt.id })}
              aria-pressed={settings.sizePreset === opt.id}
              className={`font-tomato-expressive cursor-pointer rounded-xl px-2.5 py-2 text-xs transition-all ${
                settings.sizePreset === opt.id
                  ? "bg-md-primary-container text-md-on-primary-container"
                  : "bg-tomato-list-item text-md-on-surface hover:bg-md-surface-container-highest"
              }`}
            >
              {opt.label}
            </button>
          ))}
        </div>
      </div>

      {/* Position presets */}
      <div className="space-y-1.5">
        <span className="font-tomato-expressive px-1 text-xs text-md-on-surface-variant">
          {t("widget.position")}
        </span>
        <div className="grid grid-cols-2 gap-1.5">
          {positionOptions.map((opt) => (
            <button
              key={opt.id}
              type="button"
              onClick={() => applyPatch({ positionPreset: opt.id })}
              aria-pressed={settings.positionPreset === opt.id}
              className={`font-tomato-expressive cursor-pointer rounded-xl px-2.5 py-2 text-xs transition-all ${
                settings.positionPreset === opt.id
                  ? "bg-md-primary-container text-md-on-primary-container"
                  : "bg-tomato-list-item text-md-on-surface hover:bg-md-surface-container-highest"
              }`}
            >
              {opt.label}
            </button>
          ))}
        </div>
      </div>

      {/* Monitor selector + Reset position */}
      <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
        {monitors.length > 0 && (
          <label className="flex items-center gap-1.5 text-xs text-md-on-surface-variant">
            <Monitor className="h-3.5 w-3.5" aria-hidden="true" />
            <span>{t("widget.monitor")}:</span>
            <select
              value={settings.monitorId ?? monitors[0].id}
              onChange={(e) => applyPatch({ monitorId: e.target.value })}
              className="rounded-lg bg-tomato-list-item px-2 py-1 text-xs text-md-on-surface focus:outline-none focus:ring-2 focus:ring-md-primary"
            >
              {monitors.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.name} ({m.width}×{m.height})
                </option>
              ))}
            </select>
          </label>
        )}

        <button
          type="button"
          onClick={handleResetPosition}
          className="font-tomato-expressive flex cursor-pointer items-center gap-1 rounded-full bg-tomato-list-item px-3 py-1.5 text-xs text-md-on-surface hover:bg-md-surface-container-highest"
        >
          <RotateCcw className="h-3.5 w-3.5" aria-hidden="true" />
          <span>{t("widget.reset_position")}</span>
        </button>
      </div>
    </section>
  );
}
