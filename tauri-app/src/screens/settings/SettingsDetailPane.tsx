/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

import { useState } from "react";
import {
  ArrowLeft,
  Bell,
  CheckCircle2,
  CircleDashed,
  Clock,
  Download,
  Globe,
  Minus,
  MoonStar,
  Plus,
  Scale,
  Settings,
  Sparkles,
  Tag,
  Trash2,
  Upload,
  Vibrate,
  Volume2,
} from "lucide-react";
import { DetailPlaceholder } from "../../components/m3/AdaptivePanes";
import {
  SegmentedListGroup,
  SegmentedListItem,
} from "../../components/m3/SegmentedList";
import { useTranslation } from "../../i18n/I18nContext";
import { SUPPORTED_LANGUAGES } from "../../i18n/translations";
import {
  isTauriRuntime,
  type AppMetadata,
  type AudioStatus,
  type WindowBlueprint,
} from "../../lib/tauri";
import type { TopicPreview } from "../timer/types";
import { SettingsSwitchRow } from "./SettingsSwitchRow";
import { WidgetControlCard } from "./WidgetControlCard";
import {
  ALARM_SOUNDS,
  type SettingsPreviewState,
  type SettingsSection,
  type ThemeMode,
} from "./types";

interface SettingsDetailPaneProps {
  section: SettingsSection | null;
  onBack: () => void;
  settings: SettingsPreviewState;
  onUpdateSettings: (patch: Partial<SettingsPreviewState>) => void;
  themeMode: ThemeMode;
  onChangeTheme: (mode: ThemeMode) => void;
  topics: TopicPreview[];
  currentTopicId: string;
  onAddTopic: (name: string) => void;
  onDeleteTopic: (id: string) => void;
  metadata: AppMetadata | null;
  blueprints: WindowBlueprint[];
  openWindows: string[];
  audioStatus?: AudioStatus;
  onPreviewAlarm?: (soundLabel?: string, volume?: number) => void;
  errorMessage?: string | null;
}

function DetailHeader({
  title,
  subtitle,
  onBack,
}: {
  title: string;
  subtitle?: string;
  onBack: () => void;
}) {
  return (
    <header className="flex items-center gap-3">
      <button
        type="button"
        onClick={onBack}
        aria-label="Voltar para configurações"
        className="flex h-10 w-10 cursor-pointer items-center justify-center rounded-full bg-md-surface-container-high text-md-on-surface min-[840px]:hidden"
      >
        <ArrowLeft className="h-5 w-5" aria-hidden="true" />
      </button>
      <div>
        <h2 className="font-tomato-topbar text-2xl leading-7 text-md-on-surface">
          {title}
        </h2>
        {subtitle && (
          <p className="font-tomato-regular mt-0.5 text-xs text-md-on-surface-variant">
            {subtitle}
          </p>
        )}
      </div>
    </header>
  );
}

function MinuteStepper({
  label,
  value,
  min,
  max,
  onChange,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  onChange: (next: number) => void;
}) {
  return (
    <div className="flex flex-col items-center gap-2 rounded-[20px] bg-tomato-list-item p-3.5 text-center">
      <span className="font-tomato-expressive text-xs text-md-on-surface-variant">
        {label}
      </span>
      <span className="font-tomato-clock text-3xl text-md-on-surface">
        {value}
        <span className="font-tomato-regular ml-0.5 text-xs text-md-on-surface-variant">
          m
        </span>
      </span>
      <div className="flex items-center gap-1.5">
        <button
          type="button"
          onClick={() => onChange(Math.max(min, value - 1))}
          aria-label={`Diminuir ${label}`}
          className="flex h-8 w-8 cursor-pointer items-center justify-center rounded-full bg-md-secondary-container text-md-on-secondary-container transition-transform active:scale-95"
        >
          <Minus className="h-4 w-4" aria-hidden="true" />
        </button>
        <button
          type="button"
          onClick={() => onChange(Math.min(max, value + 1))}
          aria-label={`Aumentar ${label}`}
          className="flex h-8 w-8 cursor-pointer items-center justify-center rounded-full bg-md-secondary-container text-md-on-secondary-container transition-transform active:scale-95"
        >
          <Plus className="h-4 w-4" aria-hidden="true" />
        </button>
      </div>
    </div>
  );
}

const COLOR_SWATCHES = [
  { id: "olive", name: "Olive (Tomato)", hex: "#4c662b" },
  { id: "teal", name: "Teal", hex: "#386663" },
  { id: "sage", name: "Sage", hex: "#586249" },
  { id: "terracotta", name: "Terracotta", hex: "#9c432e" },
  { id: "indigo", name: "Indigo", hex: "#465896" },
];

export function SettingsDetailPane({
  section,
  onBack,
  settings,
  onUpdateSettings,
  themeMode,
  onChangeTheme,
  topics,
  currentTopicId,
  onAddTopic,
  onDeleteTopic,
  metadata,
  blueprints,
  openWindows,
  audioStatus,
  onPreviewAlarm,
  errorMessage,
}: SettingsDetailPaneProps) {
  const { language, setLanguage, t } = useTranslation();
  const [newTopicName, setNewTopicName] = useState("");
  const [selectedSwatch, setSelectedSwatch] = useState("olive");

  if (!section) {
    return (
      <DetailPlaceholder
        icon={Settings}
        label="Selecione uma categoria nas configurações."
      />
    );
  }

  return (
    <div className="mx-auto flex w-full max-w-2xl flex-col gap-5 px-6 pb-36 pt-5">
      {errorMessage && (
        <div
          role="alert"
          className="font-tomato-regular rounded-[18px] bg-md-error-container px-4 py-3 text-xs text-md-on-error-container"
        >
          {errorMessage}
        </div>
      )}
      {/* 1. TIMER SETTINGS */}
      {section === "timer" && (
        <>
          <DetailHeader
            title={t("settings.section.timer")}
            subtitle={t("settings.timer.subtitle")}
            onBack={onBack}
          />

          <section className="space-y-3 rounded-[24px] bg-md-surface-container p-4">
            <h3 className="font-tomato-expressive px-1 text-sm text-md-on-surface-variant">
              {t("settings.timer.session_durations")}
            </h3>
            <div className="grid grid-cols-3 gap-2.5">
              <MinuteStepper
                label={t("timer.mode.focus")}
                value={settings.focusMinutes}
                min={5}
                max={120}
                onChange={(v) => onUpdateSettings({ focusMinutes: v })}
              />
              <MinuteStepper
                label={t("timer.mode.short_break")}
                value={settings.shortBreakMinutes}
                min={1}
                max={30}
                onChange={(v) => onUpdateSettings({ shortBreakMinutes: v })}
              />
              <MinuteStepper
                label={t("timer.mode.long_break")}
                value={settings.longBreakMinutes}
                min={5}
                max={60}
                onChange={(v) => onUpdateSettings({ longBreakMinutes: v })}
              />
            </div>

            <div className="rounded-[20px] bg-tomato-list-item p-4">
              <div className="flex items-center justify-between">
                <span className="font-tomato-expressive text-sm text-md-on-surface">
                  {t("settings.timer.sessions_before_long_break")}
                </span>
                <span className="font-tomato-expressive rounded-full bg-md-primary-container px-2.5 py-0.5 text-xs text-md-on-primary-container">
                  {settings.sessionsBeforeLongBreak}
                </span>
              </div>
              <input
                type="range"
                min={1}
                max={8}
                value={settings.sessionsBeforeLongBreak}
                onChange={(e) =>
                  onUpdateSettings({
                    sessionsBeforeLongBreak: Number(e.target.value),
                  })
                }
                aria-label="Focus sessions before long break"
                className="mt-3 w-full accent-[var(--md-primary)]"
              />
            </div>
          </section>

          <SegmentedListGroup>
            <SettingsSwitchRow
              index={0}
              count={3}
              title={t("settings.timer.autostart")}
              supporting={t("settings.timer.autostart_desc")}
              leading={<Clock className="h-5 w-5" aria-hidden="true" />}
              checked={settings.autostartNextSession}
              onChange={(v) => onUpdateSettings({ autostartNextSession: v })}
            />
            <SettingsSwitchRow
              index={1}
              count={3}
              title={t("settings.timer.aod")}
              supporting={t("settings.timer.aod_desc")}
              leading={<Sparkles className="h-5 w-5" aria-hidden="true" />}
              checked={settings.alwaysOnDisplay}
              onChange={(v) => onUpdateSettings({ alwaysOnDisplay: v })}
            />
            <SettingsSwitchRow
              index={2}
              count={3}
              title={t("settings.timer.dnd")}
              supporting={t("settings.timer.dnd_desc")}
              leading={<MoonStar className="h-5 w-5" aria-hidden="true" />}
              checked={settings.doNotDisturb}
              onChange={(v) => onUpdateSettings({ doNotDisturb: v })}
            />
          </SegmentedListGroup>
        </>
      )}

      {/* 2. TOPICS SETTINGS */}
      {section === "topics" && (
        <>
          <DetailHeader
            title={t("settings.section.topics")}
            subtitle={t("settings.topics.subtitle")}
            onBack={onBack}
          />

          <form
            onSubmit={(e) => {
              e.preventDefault();
              const trimmed = newTopicName.trim();
              if (!trimmed) return;
              onAddTopic(trimmed);
              setNewTopicName("");
            }}
            className="flex gap-2 rounded-[24px] bg-md-surface-container p-3"
          >
            <input
              type="text"
              value={newTopicName}
              onChange={(e) => setNewTopicName(e.target.value)}
              placeholder={t("settings.topics.add_placeholder")}
              aria-label={t("settings.topics.add_placeholder").replace(/\.\.\.$/, "")}
              className="font-tomato-regular min-w-0 flex-1 rounded-full bg-tomato-list-item px-4 py-2.5 text-sm text-md-on-surface placeholder:text-md-on-surface-variant/70 focus:outline-none focus:ring-2 focus:ring-md-primary"
            />
            <button
              type="submit"
              className="font-tomato-expressive inline-flex cursor-pointer items-center gap-1.5 rounded-full bg-md-primary px-5 py-2.5 text-sm text-md-on-primary transition-opacity hover:opacity-90"
            >
              <Plus className="h-4 w-4" aria-hidden="true" />
              {t("settings.topics.add_button")}
            </button>
          </form>

          <SegmentedListGroup>
            {topics.map((topic, idx) => {
              const isDefault = topic.id === "default" || topic.id === "1";
              const isActive = topic.id === currentTopicId;
              const displayName =
                isDefault && topic.name === "Default"
                  ? t("topic.default_name")
                  : topic.name;
              return (
                <SegmentedListItem
                  key={topic.id}
                  index={idx}
                  count={topics.length}
                  selected={isActive}
                  leading={<Tag className="h-5 w-5" aria-hidden="true" />}
                  title={displayName}
                  supporting={`${topic.focusMinutes}m ${t("settings.topics.summary_focus")} · ${topic.shortBreakMinutes}m ${t("settings.topics.summary_short")} · ${topic.longBreakMinutes}m ${t("settings.topics.summary_long")}`}
                  trailing={
                    <div className="flex items-center gap-2">
                      {isActive && (
                        <span className="font-tomato-expressive rounded-full bg-md-primary px-2.5 py-0.5 text-[11px] text-md-on-primary">
                          {t("settings.topics.active")}
                        </span>
                      )}
                      {!isDefault && (
                        <button
                          type="button"
                          onClick={(e) => {
                            e.stopPropagation();
                            onDeleteTopic(topic.id);
                          }}
                          aria-label={`Remover tópico ${displayName}`}
                          className="flex h-8 w-8 cursor-pointer items-center justify-center rounded-full text-md-on-surface-variant hover:bg-md-error-container hover:text-md-on-error-container"
                        >
                          <Trash2 className="h-4 w-4" aria-hidden="true" />
                        </button>
                      )}
                    </div>
                  }
                />
              );
            })}
          </SegmentedListGroup>
        </>
      )}

      {/* 3. ALARM SETTINGS */}
      {section === "alarm" && (
        <>
          <DetailHeader
            title={t("settings.section.alarm")}
            subtitle={
              audioStatus?.status === "unavailable"
                ? `${t("settings.alarm.unavailable_prefix")}: ${audioStatus.reason}`
                : t("settings.alarm.subtitle")
            }
            onBack={onBack}
          />

          <SegmentedListGroup>
            <SettingsSwitchRow
              index={0}
              count={3}
              title={t("settings.alarm.sound_toggle")}
              supporting={t("settings.alarm.sound_toggle_desc")}
              leading={<Bell className="h-5 w-5" aria-hidden="true" />}
              checked={settings.alarmEnabled}
              onChange={(v) => onUpdateSettings({ alarmEnabled: v })}
            />
            <SettingsSwitchRow
              index={1}
              count={3}
              title={t("settings.alarm.media_volume")}
              supporting={t("settings.alarm.media_volume_desc")}
              leading={<Volume2 className="h-5 w-5" aria-hidden="true" />}
              checked={settings.useMediaVolume}
              onChange={(v) => onUpdateSettings({ useMediaVolume: v })}
            />
            <SettingsSwitchRow
              index={2}
              count={3}
              title={t("settings.alarm.vibrate")}
              supporting={t("settings.alarm.vibrate_desc")}
              leading={<Vibrate className="h-5 w-5" aria-hidden="true" />}
              checked={settings.vibrateEnabled}
              onChange={(v) => onUpdateSettings({ vibrateEnabled: v })}
            />
          </SegmentedListGroup>

          <section className="space-y-3 rounded-[24px] bg-md-surface-container p-4">
            <div className="flex items-center justify-between px-1">
              <span className="font-tomato-expressive text-sm text-md-on-surface">
                {t("settings.alarm.volume")}
              </span>
              <div className="flex items-center gap-2">
                <span className="font-tomato-expressive text-xs tabular-nums text-md-primary">
                  {settings.alarmVolume}%
                </span>
                {onPreviewAlarm && (
                  <button
                    type="button"
                    onClick={() =>
                      onPreviewAlarm(settings.alarmSound, settings.alarmVolume)
                    }
                    className="font-tomato-expressive cursor-pointer rounded-full bg-md-secondary-container px-3 py-1 text-xs text-md-on-secondary-container transition-transform active:scale-95"
                  >
                    {t("settings.alarm.preview")}
                  </button>
                )}
              </div>
            </div>
            <input
              type="range"
              min={0}
              max={100}
              value={settings.alarmVolume}
              onChange={(e) =>
                onUpdateSettings({ alarmVolume: Number(e.target.value) })
              }
              aria-label="Alarm volume"
              className="w-full accent-[var(--md-primary)]"
            />
          </section>

          <SegmentedListGroup>
            {ALARM_SOUNDS.map((sound, idx) => (
              <SegmentedListItem
                key={sound}
                index={idx}
                count={ALARM_SOUNDS.length}
                title={sound}
                selected={settings.alarmSound === sound}
                onClick={() => onUpdateSettings({ alarmSound: sound })}
              />
            ))}
          </SegmentedListGroup>
        </>
      )}

      {/* 4. APPEARANCE SETTINGS */}
      {section === "appearance" && (
        <>
          <DetailHeader
            title={t("settings.section.appearance")}
            subtitle={t("settings.appearance.subtitle")}
            onBack={onBack}
          />

          <SegmentedListGroup>
            <SegmentedListItem
              index={0}
              count={3}
              title={t("settings.appearance.light")}
              supporting={t("settings.appearance.light_desc")}
              selected={themeMode === "light"}
              onClick={() => onChangeTheme("light")}
            />
            <SegmentedListItem
              index={1}
              count={3}
              title={t("settings.appearance.dark")}
              supporting={t("settings.appearance.dark_desc")}
              selected={themeMode === "dark"}
              onClick={() => onChangeTheme("dark")}
            />
            <SegmentedListItem
              index={2}
              count={3}
              title={t("settings.appearance.amoled")}
              supporting={t("settings.appearance.amoled_desc")}
              selected={themeMode === "amoled"}
              onClick={() => onChangeTheme("amoled")}
            />
          </SegmentedListGroup>

          <section className="space-y-2.5">
            <div className="flex items-center gap-2 px-1">
              <Globe
                className="h-4 w-4 text-md-on-surface-variant"
                aria-hidden="true"
              />
              <div>
                <h3 className="font-tomato-expressive text-sm text-md-on-surface">
                  {t("settings.appearance.language")}
                </h3>
                <p className="font-tomato-regular text-xs text-md-on-surface-variant">
                  {t("settings.appearance.language_desc")}
                </p>
              </div>
            </div>
            <SegmentedListGroup>
              {SUPPORTED_LANGUAGES.map((lang, idx) => (
                <SegmentedListItem
                  key={lang.id}
                  index={idx}
                  count={SUPPORTED_LANGUAGES.length}
                  title={lang.nativeName}
                  selected={language === lang.id}
                  onClick={() => setLanguage(lang.id)}
                />
              ))}
            </SegmentedListGroup>
          </section>

          <WidgetControlCard />

          <section className="space-y-3 rounded-[24px] bg-md-surface-container p-4">
            <h3 className="font-tomato-expressive px-1 text-sm text-md-on-surface">
              {t("settings.appearance.color_scheme_preview")}
            </h3>
            <div className="flex flex-wrap gap-2.5">
              {COLOR_SWATCHES.map((swatch) => {
                const active = selectedSwatch === swatch.id;
                return (
                  <button
                    key={swatch.id}
                    type="button"
                    onClick={() => setSelectedSwatch(swatch.id)}
                    aria-pressed={active}
                    className={`flex cursor-pointer items-center gap-2 rounded-full px-3.5 py-2 text-xs font-medium transition-all ${
                      active
                        ? "bg-md-secondary-container text-md-on-secondary-container ring-2 ring-md-primary"
                        : "bg-tomato-list-item text-md-on-surface hover:bg-md-surface-container-highest"
                    }`}
                  >
                    <span
                      className="h-4 w-4 rounded-full"
                      style={{ backgroundColor: swatch.hex }}
                    />
                    {swatch.name}
                  </button>
                );
              })}
            </div>
          </section>

          <SegmentedListGroup>
            <SettingsSwitchRow
              index={0}
              count={1}
              title={t("settings.advanced.custom_decor")}
              supporting={t("settings.advanced.custom_decor_desc")}
              checked={settings.customWindowDecor}
              onChange={(v) => onUpdateSettings({ customWindowDecor: v })}
            />
          </SegmentedListGroup>
        </>
      )}

      {/* 5. BACKUP & RESTORE */}
      {section === "backup" && (
        <>
          <DetailHeader
            title={t("settings.section.backup_full")}
            subtitle={t("settings.backup.subtitle")}
            onBack={onBack}
          />

          <SegmentedListGroup>
            <SegmentedListItem
              index={0}
              count={2}
              leading={<Upload className="h-5 w-5 text-md-primary" aria-hidden="true" />}
              title={t("settings.backup.backup_data")}
              supporting={t("settings.backup.backup_data_desc")}
            />
            <SegmentedListItem
              index={1}
              count={2}
              leading={<Download className="h-5 w-5 text-md-tertiary" aria-hidden="true" />}
              title={t("settings.backup.restore_data")}
              supporting={t("settings.backup.restore_data_desc")}
            />
          </SegmentedListGroup>
        </>
      )}

      {/* 6. ABOUT */}
      {section === "about" && (
        <>
          <DetailHeader
            title={t("settings.section.about")}
            subtitle={t("settings.about.subtitle")}
            onBack={onBack}
          />

          <div className="flex items-center gap-4 rounded-[24px] bg-md-primary-container p-5 text-md-on-primary-container">
            <div className="flex h-14 w-14 shrink-0 items-center justify-center rounded-2xl bg-md-primary text-md-on-primary">
              <Clock className="h-7 w-7" aria-hidden="true" />
            </div>
            <div>
              <h3 className="font-tomato-topbar text-2xl">
                {metadata?.name ?? "Tomato"}
              </h3>
              <p className="font-tomato-regular text-xs opacity-90">
                Versão {metadata?.version ?? "0.1.0"} · Desktop Rust + Tauri 2
                (Fase S2.4)
              </p>
            </div>
          </div>

          <SegmentedListGroup>
            <SegmentedListItem
              index={0}
              count={2}
              title="Autoria original e colaboradores"
              supporting={`Derivado do projeto Tomato de ${metadata?.originalAuthor ?? "Nishant Mishra"} e colaboradores Pomodoro-Tomato.`}
            />
            <SegmentedListItem
              index={1}
              count={2}
              leading={<Scale className="h-5 w-5 text-md-primary" aria-hidden="true" />}
              title={`Licença ${metadata?.license ?? "GPL-3.0-or-later"}`}
              supporting="GNU General Public License v3.0 — software livre com copyleft preservado integralmente."
            />
          </SegmentedListGroup>
        </>
      )}

      {/* 7. ADVANCED (S1 IPC & Multi-window diagnostics) */}
      {section === "advanced" && (
        <>
          <DetailHeader
            title={t("settings.section.advanced")}
            subtitle={`Runtime: ${isTauriRuntime() ? "Tauri Desktop" : "Web Preview"} · Janelas abertas: ${openWindows.length > 0 ? openWindows.join(", ") : "main"}`}
            onBack={onBack}
          />

          <SegmentedListGroup>
            {blueprints.map((win, index) => (
              <SegmentedListItem
                key={win.label}
                index={index}
                count={blueprints.length}
                leading={
                  win.implemented ? (
                    <CheckCircle2
                      className="h-5 w-5 text-md-primary"
                      aria-hidden="true"
                    />
                  ) : (
                    <CircleDashed
                      className="h-5 w-5 text-md-tertiary"
                      aria-hidden="true"
                    />
                  )
                }
                title={`${win.title} (${win.label})`}
                supporting={`Rota ${win.route} · ${win.width}×${win.height}${
                  win.clickThroughCapable ? " · Click-through" : ""
                }${win.obsIndependentCapture ? " · OBS Independente" : ""}`}
                trailing={
                  <span
                    className={`font-tomato-expressive rounded-full px-2.5 py-0.5 text-[11px] ${
                      win.implemented
                        ? "bg-md-primary-container text-md-on-primary-container"
                        : "bg-md-surface-container-highest text-md-on-surface-variant"
                    }`}
                  >
                    {win.implemented ? "Ativa" : "S4"}
                  </span>
                }
              />
            ))}
          </SegmentedListGroup>
        </>
      )}
    </div>
  );
}
