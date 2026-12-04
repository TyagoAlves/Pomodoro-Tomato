/*
 * Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
 *
 * This file is part of Tomato - a minimalist pomodoro timer.
 *
 * Tomato is free software: you can redistribute it and/or modify it under the terms of the GNU
 * General Public License as published by the Free Software Foundation, either version 3 of the
 * License, or (at your option) any later version.
 *
 * Tomato is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even
 * the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU General
 * Public License for more details.
 *
 * You should have received a copy of the GNU General Public License along with Tomato.
 * If not, see <https://www.gnu.org/licenses/>.
 */

use std::collections::BTreeMap;
use std::f32::consts::PI;
use std::fs::File;
use std::future::Future;
use std::io::BufReader;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use rodio::buffer::SamplesBuffer;
use rodio::{Decoder, OutputStream, Sink, Source};
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, oneshot};

pub const PREF_ALARM_ENABLED: &str = "alarm.enabled";
pub const PREF_ALARM_VOLUME: &str = "alarm.volume";
pub const PREF_ALARM_SOUND: &str = "alarm.sound";
pub const PREF_ALARM_LOOP: &str = "alarm.loop";

pub const PRESET_SOFT_CHIME: &str = "soft_chime";
pub const PRESET_MARIMBA: &str = "marimba";
pub const PRESET_CLASSIC_BELL: &str = "classic_bell";
pub const PRESET_DIGITAL_PULSE: &str = "digital_pulse";

const SAMPLE_RATE: u32 = 44_100;

/// Observable audio subsystem status. Unlike SQLite (fail-closed), audio unavailability
/// (e.g. headless CI or missing output device) degrades safely to silent mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", content = "reason", rename_all = "snake_case")]
pub enum AudioStatus {
    Ready,
    Unavailable(String),
}

/// Domain-level alarm playback configuration derived from `preferences` (with domain defaults).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlarmAudioSettings {
    pub enabled: bool,
    pub volume: u8,
    pub sound: String,
    pub loop_alarm: bool,
}

impl Default for AlarmAudioSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            volume: 80,
            sound: PRESET_SOFT_CHIME.to_string(),
            loop_alarm: true,
        }
    }
}

impl AlarmAudioSettings {
    /// Parses alarm preferences without ever writing defaults back to SQLite.
    pub fn from_preferences(prefs: &BTreeMap<String, String>) -> Self {
        let mut settings = Self::default();

        if let Some(raw) = prefs.get(PREF_ALARM_ENABLED) {
            match raw.trim().to_ascii_lowercase().as_str() {
                "true" | "1" => settings.enabled = true,
                "false" | "0" => settings.enabled = false,
                _ => {}
            }
        }

        if let Some(raw) = prefs.get(PREF_ALARM_VOLUME) {
            if let Ok(parsed) = raw.trim().parse::<u8>() {
                settings.volume = parsed.min(100);
            }
        }

        if let Some(raw) = prefs.get(PREF_ALARM_SOUND) {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                settings.sound = trimmed.to_string();
            }
        }

        if let Some(raw) = prefs.get(PREF_ALARM_LOOP) {
            match raw.trim().to_ascii_lowercase().as_str() {
                "true" | "1" => settings.loop_alarm = true,
                "false" | "0" => settings.loop_alarm = false,
                _ => {}
            }
        }

        settings
    }
}

pub type AudioFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

const AUDIO_PREVIEW_TIMEOUT: Duration = Duration::from_secs(5);

/// Abstract audio notification boundary for the Pomodoro actor, enabling deterministic
/// headless tests without depending on OS audio hardware.
pub trait AudioNotifier: Send + Sync {
    fn play_session_alarm(&self, settings: AlarmAudioSettings);
    fn stop_session_alarm(&self);
    fn preview_alarm(&self, settings: AlarmAudioSettings) -> AudioFuture<'_, Result<(), String>>;
    fn stop_preview(&self);
    fn audio_status(&self) -> AudioStatus;
}

/// Zero-cost silent notifier for headless engine tests that do not test audio.
#[derive(Debug, Default)]
pub struct NoopAudioNotifier;

impl AudioNotifier for NoopAudioNotifier {
    fn play_session_alarm(&self, _settings: AlarmAudioSettings) {}
    fn stop_session_alarm(&self) {}
    fn preview_alarm(&self, _settings: AlarmAudioSettings) -> AudioFuture<'_, Result<(), String>> {
        Box::pin(async { Ok(()) })
    }
    fn stop_preview(&self) {}
    fn audio_status(&self) -> AudioStatus {
        AudioStatus::Ready
    }
}

enum AudioCommand {
    PlaySession(AlarmAudioSettings),
    StopSession,
    Preview {
        settings: AlarmAudioSettings,
        reply: oneshot::Sender<Result<(), String>>,
    },
    StopPreview,
    Shutdown {
        reply: oneshot::Sender<()>,
    },
}

/// Native audio engine running `rodio::OutputStream` exclusively on a dedicated OS thread
/// (`tomato-audio-worker`). Never blocks Tokio worker threads or the Pomodoro actor.
#[derive(Clone)]
pub struct RodioAudioEngine {
    tx: mpsc::Sender<AudioCommand>,
    status: AudioStatus,
    worker_join: Arc<Mutex<Option<JoinHandle<()>>>>,
}

impl RodioAudioEngine {
    pub fn spawn() -> Self {
        let (tx, mut rx) = mpsc::channel::<AudioCommand>(32);
        let (init_tx, init_rx) = std::sync::mpsc::channel::<AudioStatus>();

        let handle = std::thread::Builder::new()
            .name("tomato-audio-worker".to_string())
            .spawn(move || {
                let output = OutputStream::try_default();
                let (status, stream_state) = match output {
                    Ok((stream, handle)) => (AudioStatus::Ready, Some((stream, handle))),
                    Err(err) => (
                        AudioStatus::Unavailable(format!(
                            "No audio output device available: {err}"
                        )),
                        None,
                    ),
                };

                let _ = init_tx.send(status);

                let mut active_sink: Option<Sink> = None;
                let mut session_active = false;

                while let Some(cmd) = rx.blocking_recv() {
                    match cmd {
                        AudioCommand::PlaySession(settings) => {
                            // Session alarm ALWAYS takes immediate priority over any preview.
                            if let Some(sink) = active_sink.take() {
                                sink.stop();
                            }
                            session_active = true;

                            if !settings.enabled || settings.volume == 0 {
                                continue;
                            }

                            if let Some((_, ref stream_handle)) = stream_state {
                                if let Ok(sink) = Sink::try_new(stream_handle) {
                                    sink.set_volume(f32::from(settings.volume.min(100)) / 100.0);
                                    let _ = append_sound_to_sink(
                                        &sink,
                                        &settings.sound,
                                        settings.loop_alarm,
                                        true,
                                    );
                                    sink.play();
                                    active_sink = Some(sink);
                                }
                            }
                        }
                        AudioCommand::StopSession => {
                            session_active = false;
                            if let Some(sink) = active_sink.take() {
                                sink.stop();
                            }
                        }
                        AudioCommand::Preview { settings, reply } => {
                            if session_active {
                                let _ = reply.send(Err(
                                    "Cannot preview alarm while session alarm is ringing"
                                        .to_string(),
                                ));
                                continue;
                            }

                            if let Some(sink) = active_sink.take() {
                                sink.stop();
                            }

                            if settings.volume == 0 {
                                let _ = reply.send(Ok(()));
                                continue;
                            }

                            let Some((_, ref stream_handle)) = stream_state else {
                                let _ = reply
                                    .send(Err("Audio output device is unavailable".to_string()));
                                continue;
                            };

                            match Sink::try_new(stream_handle) {
                                Ok(sink) => {
                                    sink.set_volume(f32::from(settings.volume.min(100)) / 100.0);
                                    let res =
                                        append_sound_to_sink(&sink, &settings.sound, false, false);
                                    match res {
                                        Ok(()) => {
                                            sink.play();
                                            active_sink = Some(sink);
                                            let _ = reply.send(Ok(()));
                                        }
                                        Err(err) => {
                                            sink.stop();
                                            let _ = reply.send(Err(err));
                                        }
                                    }
                                }
                                Err(err) => {
                                    let _ = reply
                                        .send(Err(format!("Failed to create audio sink: {err}")));
                                }
                            }
                        }
                        AudioCommand::StopPreview => {
                            if !session_active {
                                if let Some(sink) = active_sink.take() {
                                    sink.stop();
                                }
                            }
                        }
                        AudioCommand::Shutdown { reply } => {
                            if let Some(sink) = active_sink.take() {
                                sink.stop();
                            }
                            let _ = reply.send(());
                            break;
                        }
                    }
                }
            });

        match handle {
            Ok(join_handle) => {
                let status = init_rx.recv().unwrap_or_else(|_| {
                    AudioStatus::Unavailable("Audio worker terminated during startup".to_string())
                });
                Self {
                    tx,
                    status,
                    worker_join: Arc::new(Mutex::new(Some(join_handle))),
                }
            }
            Err(err) => Self {
                tx,
                status: AudioStatus::Unavailable(format!(
                    "Failed to spawn tomato-audio-worker thread: {err}"
                )),
                worker_join: Arc::new(Mutex::new(None)),
            },
        }
    }

    /// Stops any active `Sink` and awaits confirmation that `tomato-audio-worker` has exited.
    pub async fn shutdown_and_join(&self) {
        let (reply, rx) = oneshot::channel();
        let _ = self.tx.send(AudioCommand::Shutdown { reply }).await;
        let _ = rx.await;

        let handle_opt = self.worker_join.lock().ok().and_then(|mut g| g.take());
        if let Some(handle) = handle_opt {
            let _ = tokio::task::spawn_blocking(move || {
                let _ = handle.join();
            })
            .await;
        }
    }

    #[cfg(test)]
    pub(crate) fn is_worker_finished(&self) -> bool {
        match self.worker_join.lock() {
            Ok(guard) => match guard.as_ref() {
                None => true,
                Some(h) => h.is_finished(),
            },
            Err(_) => true,
        }
    }
}

impl AudioNotifier for RodioAudioEngine {
    fn play_session_alarm(&self, settings: AlarmAudioSettings) {
        let _ = self.tx.try_send(AudioCommand::PlaySession(settings));
    }

    fn stop_session_alarm(&self) {
        let _ = self.tx.try_send(AudioCommand::StopSession);
    }

    fn preview_alarm(&self, settings: AlarmAudioSettings) -> AudioFuture<'_, Result<(), String>> {
        let tx = self.tx.clone();
        Box::pin(async move {
            let (reply, rx) = oneshot::channel();
            tokio::time::timeout(AUDIO_PREVIEW_TIMEOUT, async move {
                tx.send(AudioCommand::Preview { settings, reply })
                    .await
                    .map_err(|_| "Audio worker is stopped".to_string())?;
                rx.await
                    .map_err(|_| "Audio worker dropped preview reply".to_string())?
            })
            .await
            .map_err(|_| "Audio preview timed out".to_string())?
        })
    }

    fn stop_preview(&self) {
        let _ = self.tx.try_send(AudioCommand::StopPreview);
    }

    fn audio_status(&self) -> AudioStatus {
        self.status.clone()
    }
}

fn append_sound_to_sink(
    sink: &Sink,
    sound: &str,
    loop_sound: bool,
    fallback_to_preset_on_file_error: bool,
) -> Result<(), String> {
    if is_builtin_preset(sound) {
        let samples = generate_preset_samples(sound);
        let buf = SamplesBuffer::new(1, SAMPLE_RATE, samples);
        if loop_sound {
            sink.append(buf.repeat_infinite());
        } else {
            sink.append(buf);
        }
        return Ok(());
    }

    // Attempt to decode local audio file (.wav / .ogg / .mp3).
    let file_res = File::open(sound)
        .map_err(|e| format!("Failed to open audio file '{sound}': {e}"))
        .and_then(|file| {
            Decoder::new(BufReader::new(file))
                .map_err(|e| format!("Failed to decode audio file '{sound}': {e}"))
        });

    match file_res {
        Ok(source) => {
            if loop_sound {
                sink.append(source.repeat_infinite());
            } else {
                sink.append(source);
            }
            Ok(())
        }
        Err(_err) if fallback_to_preset_on_file_error => {
            let samples = generate_preset_samples(PRESET_SOFT_CHIME);
            let buf = SamplesBuffer::new(1, SAMPLE_RATE, samples);
            if loop_sound {
                sink.append(buf.repeat_infinite());
            } else {
                sink.append(buf);
            }
            Ok(())
        }
        Err(err) => Err(err),
    }
}

pub fn is_builtin_preset(sound: &str) -> bool {
    matches!(
        sound,
        PRESET_SOFT_CHIME | PRESET_MARIMBA | PRESET_CLASSIC_BELL | PRESET_DIGITAL_PULSE
    )
}

/// Synthesizes deterministic in-memory mono PCM buffers (44.1 kHz) for the 4 built-in
/// S2.4 alarm presets, guaranteeing zero external asset dependencies.
pub fn generate_preset_samples(preset: &str) -> Vec<f32> {
    match preset {
        PRESET_MARIMBA => {
            // Warm 3-note ascending triad: F4 (349.23Hz), A4 (440Hz), C5 (523.25Hz)
            let mut out = Vec::with_capacity((SAMPLE_RATE as usize) * 2);
            for freq in [349.23_f32, 440.0, 523.25] {
                append_tone(&mut out, freq, 0.28, 7.5, 0.35, &[1.0, 0.25]);
            }
            append_silence(&mut out, 0.65);
            out
        }
        PRESET_CLASSIC_BELL => {
            // Double metallic bell strike with harmonic partials
            let mut out = Vec::with_capacity((SAMPLE_RATE as usize) * 2);
            for _ in 0..2 {
                append_tone(&mut out, 880.0, 0.55, 4.5, 0.30, &[1.0, 0.45, 0.20]);
                append_silence(&mut out, 0.12);
            }
            append_silence(&mut out, 0.60);
            out
        }
        PRESET_DIGITAL_PULSE => {
            // Clean dual digital beep with anti-click envelope
            let mut out = Vec::with_capacity((SAMPLE_RATE as usize) * 2);
            for _ in 0..2 {
                append_pulse(&mut out, 1000.0, 0.14, 0.28);
                append_silence(&mut out, 0.10);
            }
            append_silence(&mut out, 0.70);
            out
        }
        _ => {
            // PRESET_SOFT_CHIME: gentle harmonic chime (C5 + E5 + G5)
            let mut out = Vec::with_capacity((SAMPLE_RATE as usize) * 2);
            append_chord(&mut out, &[523.25, 659.25, 783.99], 0.95, 3.2, 0.25);
            append_silence(&mut out, 0.65);
            out
        }
    }
}

fn append_tone(
    out: &mut Vec<f32>,
    base_freq: f32,
    duration_secs: f32,
    decay: f32,
    gain: f32,
    partials: &[f32],
) {
    let total_samples = (duration_secs * SAMPLE_RATE as f32) as usize;
    let attack_samples = (0.008 * SAMPLE_RATE as f32) as usize;
    for i in 0..total_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let attack = if i < attack_samples {
            i as f32 / attack_samples.max(1) as f32
        } else {
            1.0
        };
        let env = attack * (-decay * t).exp();
        let mut sample = 0.0_f32;
        for (idx, amp) in partials.iter().enumerate() {
            let harmonic = (idx + 1) as f32;
            sample += amp * (2.0 * PI * base_freq * harmonic * t).sin();
        }
        out.push((sample * env * gain).clamp(-0.95, 0.95));
    }
}

fn append_chord(out: &mut Vec<f32>, freqs: &[f32], duration_secs: f32, decay: f32, gain: f32) {
    let total_samples = (duration_secs * SAMPLE_RATE as f32) as usize;
    let attack_samples = (0.015 * SAMPLE_RATE as f32) as usize;
    let norm = 1.0 / (freqs.len().max(1) as f32);
    for i in 0..total_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let attack = if i < attack_samples {
            i as f32 / attack_samples.max(1) as f32
        } else {
            1.0
        };
        let env = attack * (-decay * t).exp();
        let sum: f32 = freqs.iter().map(|&f| (2.0 * PI * f * t).sin()).sum();
        out.push((sum * norm * env * gain).clamp(-0.95, 0.95));
    }
}

fn append_pulse(out: &mut Vec<f32>, freq: f32, duration_secs: f32, gain: f32) {
    let total_samples = (duration_secs * SAMPLE_RATE as f32) as usize;
    let fade_samples = (0.005 * SAMPLE_RATE as f32) as usize;
    for i in 0..total_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let fade_in = if i < fade_samples {
            i as f32 / fade_samples.max(1) as f32
        } else {
            1.0
        };
        let fade_out = if i + fade_samples > total_samples {
            (total_samples - i) as f32 / fade_samples.max(1) as f32
        } else {
            1.0
        };
        let env = fade_in.min(fade_out);
        let sample = (2.0 * PI * freq * t).sin();
        out.push((sample * env * gain).clamp(-0.95, 0.95));
    }
}

fn append_silence(out: &mut Vec<f32>, duration_secs: f32) {
    let count = (duration_secs * SAMPLE_RATE as f32) as usize;
    out.resize(out.len() + count, 0.0);
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use super::*;
    use crate::db::SqliteEnginePersistence;
    use crate::engine::state::DEFAULT_RETRY_BASE_BACKOFF;
    use crate::engine::types::{TimerStatus, TopicTimerConfig};
    use crate::engine::PomodoroEngineHandle;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum MockAudioEvent {
        PlaySession(AlarmAudioSettings),
        StopSession,
        Preview(AlarmAudioSettings),
        StopPreview,
    }

    #[derive(Default)]
    struct MockAudioNotifier {
        events: Mutex<Vec<MockAudioEvent>>,
    }

    impl MockAudioNotifier {
        fn recorded(&self) -> Vec<MockAudioEvent> {
            self.events.lock().unwrap().clone()
        }
    }

    impl AudioNotifier for MockAudioNotifier {
        fn play_session_alarm(&self, settings: AlarmAudioSettings) {
            self.events
                .lock()
                .unwrap()
                .push(MockAudioEvent::PlaySession(settings));
        }

        fn stop_session_alarm(&self) {
            self.events
                .lock()
                .unwrap()
                .push(MockAudioEvent::StopSession);
        }

        fn preview_alarm(
            &self,
            settings: AlarmAudioSettings,
        ) -> AudioFuture<'_, Result<(), String>> {
            self.events
                .lock()
                .unwrap()
                .push(MockAudioEvent::Preview(settings));
            Box::pin(async { Ok(()) })
        }

        fn stop_preview(&self) {
            self.events
                .lock()
                .unwrap()
                .push(MockAudioEvent::StopPreview);
        }

        fn audio_status(&self) -> AudioStatus {
            AudioStatus::Ready
        }
    }

    #[test]
    fn alarm_settings_parse_preferences_with_defaults_and_clamping() {
        let empty = BTreeMap::new();
        let defaults = AlarmAudioSettings::from_preferences(&empty);
        assert_eq!(defaults, AlarmAudioSettings::default());
        assert!(defaults.enabled);
        assert_eq!(defaults.volume, 80);
        assert_eq!(defaults.sound, PRESET_SOFT_CHIME);
        assert!(defaults.loop_alarm);

        let mut custom = BTreeMap::new();
        custom.insert(PREF_ALARM_ENABLED.to_string(), "false".to_string());
        custom.insert(PREF_ALARM_VOLUME.to_string(), "150".to_string());
        custom.insert(PREF_ALARM_SOUND.to_string(), "classic_bell".to_string());
        custom.insert(PREF_ALARM_LOOP.to_string(), "false".to_string());

        let parsed = AlarmAudioSettings::from_preferences(&custom);
        assert!(!parsed.enabled);
        assert_eq!(parsed.volume, 100);
        assert_eq!(parsed.sound, PRESET_CLASSIC_BELL);
        assert!(!parsed.loop_alarm);
    }

    #[test]
    fn all_four_builtin_presets_synthesize_valid_bounded_pcm_buffers() {
        for preset in [
            PRESET_SOFT_CHIME,
            PRESET_MARIMBA,
            PRESET_CLASSIC_BELL,
            PRESET_DIGITAL_PULSE,
        ] {
            assert!(is_builtin_preset(preset));
            let samples = generate_preset_samples(preset);
            assert!(samples.len() > SAMPLE_RATE as usize);
            let mut max_abs = 0.0_f32;
            for &s in &samples {
                assert!(s.is_finite());
                assert!((-1.0..=1.0).contains(&s));
                max_abs = max_abs.max(s.abs());
            }
            assert!(max_abs > 0.05, "preset '{preset}' was silent");
        }
    }

    #[tokio::test]
    async fn actor_triggers_play_and_stop_alarm_and_blocks_preview_during_alarm_ringing() {
        let db = SqliteEnginePersistence::open_in_memory().unwrap();
        let repo = db.repository();
        repo.set_preference(PREF_ALARM_SOUND, PRESET_MARIMBA)
            .await
            .unwrap();
        repo.set_preference(PREF_ALARM_VOLUME, "65").await.unwrap();
        repo.set_preference(PREF_ALARM_LOOP, "true").await.unwrap();

        let mock_audio = Arc::new(MockAudioNotifier::default());
        let short_topic = TopicTimerConfig {
            id: 1,
            name: "Default".to_string(),
            focus_time_ms: 1_000,
            short_break_time_ms: 1_000,
            long_break_time_ms: 1_000,
            session_length: 4,
            autostart_next_session: false,
        };

        let (handle, _) = PomodoroEngineHandle::spawn_with_audio(
            short_topic,
            Arc::new(db.clone()),
            DEFAULT_RETRY_BASE_BACKOFF,
            mock_audio.clone(),
            Some(repo),
            |_| {},
        )
        .await;

        // 1. Preview succeeds while Idle
        handle
            .preview_alarm(AlarmAudioSettings::default())
            .await
            .unwrap();

        // 2. Start 1s focus session and wait for AlarmRinging
        handle.toggle().await.unwrap();
        tokio::time::sleep(Duration::from_millis(1_350)).await;
        let ringing = handle.get_state().await.unwrap();
        assert_eq!(ringing.status, TimerStatus::AlarmRinging);
        assert!(ringing.alarm_ringing);

        // 3. Preview MUST be blocked while AlarmRinging
        let preview_err = handle
            .preview_alarm(AlarmAudioSettings::default())
            .await
            .unwrap_err();
        assert!(preview_err.contains("ringing"));

        // 4. Stop alarm silences session audio
        let stopped = handle.stop_alarm().await.unwrap();
        assert_eq!(stopped.status, TimerStatus::Idle);
        assert!(!stopped.alarm_ringing);

        let events = mock_audio.recorded();
        assert_eq!(
            events,
            vec![
                MockAudioEvent::Preview(AlarmAudioSettings::default()),
                MockAudioEvent::PlaySession(AlarmAudioSettings {
                    enabled: true,
                    volume: 65,
                    sound: PRESET_MARIMBA.to_string(),
                    loop_alarm: true,
                }),
                MockAudioEvent::StopSession,
            ]
        );

        handle.shutdown_and_join().await;
        db.shutdown_and_join().await;
    }

    #[tokio::test]
    async fn rodio_audio_worker_shuts_down_cleanly_and_joins_thread() {
        let engine = RodioAudioEngine::spawn();
        let _status = engine.audio_status();
        engine.shutdown_and_join().await;
        assert!(engine.is_worker_finished());
    }
}
