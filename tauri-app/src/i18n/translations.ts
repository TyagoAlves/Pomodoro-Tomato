/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 * Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
 */

export type AppLanguage = "en-US" | "pt-BR";

export const SUPPORTED_LANGUAGES: {
  id: AppLanguage;
  label: string;
  nativeName: string;
}[] = [
  { id: "en-US", label: "English (US)", nativeName: "English (US)" },
  { id: "pt-BR", label: "Português (Brasil)", nativeName: "Português (Brasil)" },
];

export const enUS = {
  // Navigation
  "nav.timer": "Timer",
  "nav.stats": "Stats",
  "nav.settings": "Settings",

  // Timer
  "topic.default_name": "Default",
  "timer.mode.focus": "Focus",
  "timer.mode.short_break": "Short break",
  "timer.mode.long_break": "Long break",
  "timer.up_next": "Up next",
  "timer.stop_alarm": "Stop alarm",
  "timer.reset_snackbar": "Timer reset",
  "timer.undo": "Undo",
  "timer.of": "of",
  "timer.create_new_topic": "Create new topic",
  "timer.topic_settings": "Topic settings",
  "timer.select_topic_aria": "Select topic",
  "timer.play_aria": "Play",
  "timer.pause_aria": "Pause",
  "timer.restart_aria": "Restart",
  "timer.skip_aria": "Skip to next",
  "timer.current_session": "Current session",
  "timer.active_topic": "Active topic",
  "timer.session_cycle": "Session cycle",

  // Stats
  "stats.title": "Stats",
  "stats.today": "Today",
  "stats.focus": "Focus",
  "stats.break": "Break",
  "stats.last_week": "Last week",
  "stats.last_month": "Last month",
  "stats.last_year": "Last year",
  "stats.lifetime": "Lifetime",
  "stats.total": "total",
  "stats.focus_per_day_avg": "focus per day (avg)",
  "stats.goal": "Goal",
  "stats.per_day": "/day",
  "stats.focus_break_ratio": "Focus / Break ratio",
  "stats.focus_breakdown": "Focus breakdown",
  "stats.daily_avg_time_of_day": "Daily average by time of day",
  "stats.focus_history": "Focus history",
  "stats.focus_calendar_30d": "Focus calendar (30 days)",
  "stats.bucket.morning": "Morning",
  "stats.bucket.afternoon": "Afternoon",
  "stats.bucket.evening": "Evening",
  "stats.bucket.night": "Night",
  "stats.subtitle_live": "Stats · Persisted in SQLite",
  "stats.subtitle_demo": "Stats · Sample data (S2.3)",
  "stats.select_period_placeholder": "Select a period to view details.",

  // Settings navigation
  "settings.title": "Settings",
  "settings.select_category_placeholder": "Select a category in settings.",
  "settings.section.timer": "Timer",
  "settings.section.topics": "Topics",
  "settings.section.alarm": "Alarm",
  "settings.section.appearance": "Appearance",
  "settings.section.backup": "Backup",
  "settings.section.about": "About",
  "settings.section.advanced": "Advanced",
  "settings.main.timer_desc": "Durations, DND, Always on display",
  "settings.main.topics_desc": "Manage focus topics & presets",
  "settings.main.alarm_desc": "Alarm sound, sound, vibrate, volume",
  "settings.main.appearance_desc": "Theme, language, color scheme",
  "settings.reset_data": "Reset data",
  "settings.reset_dialog.title": "Reset data?",
  "settings.reset_dialog.body":
    "Restores interface settings to Tomato's default values.",
  "settings.reset_dialog.cancel": "Cancel",
  "settings.reset_dialog.confirm": "Reset",

  // Settings: Timer
  "settings.timer.subtitle": "Durations & session behavior",
  "settings.timer.session_durations": "Session durations",
  "settings.timer.sessions_before_long_break":
    "Focus sessions before long break",
  "settings.timer.autostart": "Auto-start next session",
  "settings.timer.autostart_desc":
    "Automatically start the next focus or break interval",
  "settings.timer.aod": "Always on display",
  "settings.timer.aod_desc":
    "Show minimalist fullscreen clock while focusing",
  "settings.timer.dnd": "Do not disturb",
  "settings.timer.dnd_desc": "Silence desktop notifications during focus",

  // Settings: Topics
  "settings.topics.subtitle": "Organize focus sessions by subject",
  "settings.topics.active": "Active",
  "settings.topics.add_placeholder": "New topic name...",
  "settings.topics.add_button": "Add",
  "settings.topics.summary_focus": "focus",
  "settings.topics.summary_short": "short",
  "settings.topics.summary_long": "long",

  // Settings: Alarm
  "settings.alarm.subtitle": "Sound, volume & native rodio alerts",
  "settings.alarm.unavailable_prefix": "Audio unavailable",
  "settings.alarm.sound_toggle": "Alarm sound",
  "settings.alarm.sound_toggle_desc":
    "Play an audio alert when a focus or break session ends",
  "settings.alarm.media_volume": "Use media volume for alarm",
  "settings.alarm.media_volume_desc":
    "Follow desktop media volume instead of system alerts",
  "settings.alarm.vibrate": "Vibrate",
  "settings.alarm.vibrate_desc": "Haptic feedback on supported devices",
  "settings.alarm.volume": "Alarm volume",
  "settings.alarm.preview": "Preview",

  // Settings: Appearance & Language
  "settings.appearance.subtitle": "Material 3 Expressive theme & language",
  "settings.appearance.theme": "Theme",
  "settings.appearance.light": "Light",
  "settings.appearance.light_desc":
    "Default organic olive-green Tomato palette",
  "settings.appearance.dark": "Dark",
  "settings.appearance.dark_desc": "Material 3 Expressive dark surfaces",
  "settings.appearance.amoled": "Black (AMOLED)",
  "settings.appearance.amoled_desc":
    "Pure black background matching CustomColors.black",
  "settings.appearance.color_scheme_preview": "Color scheme preview",
  "settings.appearance.language": "Language",
  "settings.appearance.language_desc":
    "Applied immediately across main window and floating widget",

  // Settings: Advanced & Backup & About
  "settings.section.backup_full": "Backup and restore",
  "settings.backup.subtitle": "Export or restore local SQLite data",
  "settings.backup.backup_data": "Backup data",
  "settings.backup.backup_data_desc":
    "Export sessions, stats, topics, and widget preferences",
  "settings.backup.restore_data": "Restore data",
  "settings.backup.restore_data_desc":
    "Import a previously saved Tomato SQLite backup file",
  "settings.about.subtitle": "Credits, version & open-source license",
  "settings.advanced.subtitle": "Desktop window & diagnostic preferences",
  "settings.advanced.custom_decor": "Custom window decoration",
  "settings.advanced.custom_decor_desc":
    "Use Material 3 window styling on desktop",

  // Widget (S4.2)
  "widget.title": "Floating Widget",
  "widget.subtitle": "Transparent overlay for desktop & OBS Studio",
  "widget.edit_mode": "Edit Mode",
  "widget.presentation_mode": "OBS Presentation Mode",
  "widget.open": "Open widget",
  "widget.close": "Close widget",
  "widget.click_through": "Click-through enabled",
  "widget.size": "Widget size",
  "widget.size.small": "Small",
  "widget.size.medium": "Medium",
  "widget.size.large": "Large",
  "widget.position": "Position preset",
  "widget.position.top_right": "Top right",
  "widget.position.top_left": "Top left",
  "widget.position.bottom_right": "Bottom right",
  "widget.position.bottom_left": "Bottom left",
  "widget.monitor": "Monitor",
  "widget.reset_position": "Reset position",
  "widget.obs_tip":
    "In OBS Presentation Mode the widget ignores mouse clicks. Use this panel to switch back to Edit Mode.",
} as const;

export type TranslationKey = keyof typeof enUS;

export const ptBR: Record<TranslationKey, string> = {
  // Navigation
  "nav.timer": "Timer",
  "nav.stats": "Estatísticas",
  "nav.settings": "Configurações",

  // Timer
  "topic.default_name": "Padrão",
  "timer.mode.focus": "Foco",
  "timer.mode.short_break": "Pausa curta",
  "timer.mode.long_break": "Pausa longa",
  "timer.up_next": "A seguir",
  "timer.stop_alarm": "Parar alarme",
  "timer.reset_snackbar": "Timer reiniciado",
  "timer.undo": "Desfazer",
  "timer.of": "de",
  "timer.create_new_topic": "Criar novo tópico",
  "timer.topic_settings": "Configurar tópicos",
  "timer.select_topic_aria": "Selecionar tópico",
  "timer.play_aria": "Iniciar",
  "timer.pause_aria": "Pausar",
  "timer.restart_aria": "Reiniciar",
  "timer.skip_aria": "Pular para o próximo",
  "timer.current_session": "Sessão atual",
  "timer.active_topic": "Tópico ativo",
  "timer.session_cycle": "Ciclo da sessão",

  // Stats
  "stats.title": "Estatísticas",
  "stats.today": "Hoje",
  "stats.focus": "Foco",
  "stats.break": "Pausa",
  "stats.last_week": "Última semana",
  "stats.last_month": "Último mês",
  "stats.last_year": "Último ano",
  "stats.lifetime": "Total acumulado",
  "stats.total": "total",
  "stats.focus_per_day_avg": "de foco por dia (média)",
  "stats.goal": "Meta",
  "stats.per_day": "/dia",
  "stats.focus_break_ratio": "Proporção Foco / Pausa",
  "stats.focus_breakdown": "Distribuição de foco",
  "stats.daily_avg_time_of_day": "Média diária por período do dia",
  "stats.focus_history": "Histórico de foco",
  "stats.focus_calendar_30d": "Calendário de foco (30 dias)",
  "stats.bucket.morning": "Manhã",
  "stats.bucket.afternoon": "Tarde",
  "stats.bucket.evening": "Noite",
  "stats.bucket.night": "Madrugada",
  "stats.subtitle_live": "Estatísticas · Dados persistidos em SQLite",
  "stats.subtitle_demo": "Estatísticas · Dados demonstrativos (S2.3)",
  "stats.select_period_placeholder":
    "Selecione um período para visualizar os detalhes.",

  // Settings navigation
  "settings.title": "Configurações",
  "settings.select_category_placeholder":
    "Selecione uma categoria nas configurações.",
  "settings.section.timer": "Temporizador",
  "settings.section.topics": "Tópicos",
  "settings.section.alarm": "Alarme",
  "settings.section.appearance": "Aparência",
  "settings.section.backup": "Backup",
  "settings.section.about": "Sobre",
  "settings.section.advanced": "Avançado",
  "settings.main.timer_desc": "Durações, Não perturbe, Tela ativa",
  "settings.main.topics_desc": "Gerenciar tópicos e predefinições",
  "settings.main.alarm_desc": "Som do alarme, vibração e volume",
  "settings.main.appearance_desc": "Tema, idioma e esquema de cores",
  "settings.reset_data": "Redefinir dados",
  "settings.reset_dialog.title": "Redefinir dados?",
  "settings.reset_dialog.body":
    "Restaura as configurações da interface para os valores padrão do Tomato.",
  "settings.reset_dialog.cancel": "Cancelar",
  "settings.reset_dialog.confirm": "Redefinir",

  // Settings: Timer
  "settings.timer.subtitle": "Durações e comportamento das sessões",
  "settings.timer.session_durations": "Durações das sessões",
  "settings.timer.sessions_before_long_break":
    "Sessões de foco antes da pausa longa",
  "settings.timer.autostart": "Iniciar próxima sessão automaticamente",
  "settings.timer.autostart_desc":
    "Inicia automaticamente o próximo intervalo de foco ou pausa",
  "settings.timer.aod": "Tela sempre ativa",
  "settings.timer.aod_desc":
    "Exibe relógio minimalista em tela cheia durante o foco",
  "settings.timer.dnd": "Não perturbe",
  "settings.timer.dnd_desc": "Silencia notificações do sistema durante o foco",

  // Settings: Topics
  "settings.topics.subtitle": "Organize sessões de foco por assunto",
  "settings.topics.active": "Ativo",
  "settings.topics.add_placeholder": "Nome do novo tópico...",
  "settings.topics.add_button": "Adicionar",
  "settings.topics.summary_focus": "foco",
  "settings.topics.summary_short": "curta",
  "settings.topics.summary_long": "longa",

  // Settings: Alarm
  "settings.alarm.subtitle": "Som, volume e alertas nativos com rodio",
  "settings.alarm.unavailable_prefix": "Áudio indisponível",
  "settings.alarm.sound_toggle": "Som do alarme",
  "settings.alarm.sound_toggle_desc":
    "Toca um alerta sonoro ao finalizar um intervalo de foco ou pausa",
  "settings.alarm.media_volume": "Usar volume de mídia no alarme",
  "settings.alarm.media_volume_desc":
    "Segue o volume de mídia do sistema em vez de alertas",
  "settings.alarm.vibrate": "Vibrar",
  "settings.alarm.vibrate_desc": "Feedback tátil em dispositivos compatíveis",
  "settings.alarm.volume": "Volume do alarme",
  "settings.alarm.preview": "Testar",

  // Settings: Appearance & Language
  "settings.appearance.subtitle": "Tema Material 3 Expressive e idioma",
  "settings.appearance.theme": "Tema",
  "settings.appearance.light": "Claro",
  "settings.appearance.light_desc":
    "Paleta orgânica verde-oliva padrão do Tomato",
  "settings.appearance.dark": "Escuro",
  "settings.appearance.dark_desc": "Superfícies escuras Material 3 Expressive",
  "settings.appearance.amoled": "Preto (AMOLED)",
  "settings.appearance.amoled_desc": "Fundo preto puro para telas AMOLED",
  "settings.appearance.color_scheme_preview": "Prévia do esquema de cores",
  "settings.appearance.language": "Idioma",
  "settings.appearance.language_desc":
    "Aplicado imediatamente na janela principal e no widget flutuante",

  // Settings: Advanced & Backup & About
  "settings.section.backup_full": "Backup e restauração",
  "settings.backup.subtitle": "Exporte ou restaure dados locais do SQLite",
  "settings.backup.backup_data": "Fazer backup dos dados",
  "settings.backup.backup_data_desc":
    "Exportar sessões, estatísticas, tópicos e preferências",
  "settings.backup.restore_data": "Restaurar dados",
  "settings.backup.restore_data_desc":
    "Importar um arquivo de backup SQLite do Tomato",
  "settings.about.subtitle": "Créditos, versão e licença open-source",
  "settings.advanced.subtitle": "Preferências de janela e diagnóstico desktop",
  "settings.advanced.custom_decor": "Decoração de janela personalizada",
  "settings.advanced.custom_decor_desc":
    "Usar estilo de janela Material 3 no desktop",

  // Widget (S4.2)
  "widget.title": "Widget Flutuante",
  "widget.subtitle": "Overlay transparente para desktop e OBS Studio",
  "widget.edit_mode": "Modo Edição",
  "widget.presentation_mode": "Modo Apresentação OBS",
  "widget.open": "Abrir widget",
  "widget.close": "Fechar widget",
  "widget.click_through": "Click-through ativo",
  "widget.size": "Tamanho do widget",
  "widget.size.small": "Pequeno",
  "widget.size.medium": "Médio",
  "widget.size.large": "Grande",
  "widget.position": "Posição predefinida",
  "widget.position.top_right": "Superior direito",
  "widget.position.top_left": "Superior esquerdo",
  "widget.position.bottom_right": "Inferior direito",
  "widget.position.bottom_left": "Inferior esquerdo",
  "widget.monitor": "Monitor",
  "widget.reset_position": "Resetar posição",
  "widget.obs_tip":
    "No Modo Apresentação OBS o widget ignora cliques do mouse. Use este painel para voltar ao Modo Edição.",
};

const DICTIONARIES: Record<AppLanguage, Record<TranslationKey, string>> = {
  "en-US": enUS,
  "pt-BR": ptBR,
};

export function parseAppLanguage(raw: string | undefined): AppLanguage {
  if (!raw) return "en-US";
  const normalized = raw.trim().toLowerCase();
  if (normalized === "pt-br" || normalized === "pt") return "pt-BR";
  return "en-US";
}

export function translate(lang: AppLanguage, key: TranslationKey): string {
  return DICTIONARIES[lang][key] ?? enUS[key];
}
