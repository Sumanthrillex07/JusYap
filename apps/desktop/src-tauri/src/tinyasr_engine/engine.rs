//! Direct Rust TinyASR live-streaming engine with `cpal` microphone capture.
//!
//! Guarantees:
//! - Audio stays 100% in RAM (zero temp audio files written to disk).
//! - Real-time streaming partials emit `transcription.progress` with `is_live: true`.
//! - Final committed words run through full-context second-pass decoding (`beam=4`).
//! - Personal Dictionary terms bias TinyASR directly via `Session::set_context_phrases`.
//! - Never silently falls back to cloud providers.

use super::catalog::{find_pack, find_pack_for_lang, installed_languages, join_words};
use super::manager::TinyAsrManager;
use crate::storage::DictionaryEntry;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig};
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const TARGET_SAMPLE_RATE: u32 = 16_000;
const SOFT_LIMIT_SAMPLES: usize = 600 * TARGET_SAMPLE_RATE as usize; // 10 min
const HARD_LIMIT_SAMPLES: usize = 1800 * TARGET_SAMPLE_RATE as usize; // 30 min
const LID_BUFFER_SAMPLES: usize = (TARGET_SAMPLE_RATE as usize * 3) / 2; // 1.5 s

#[derive(Debug, Clone)]
pub struct TinyAsrSessionConfig {
    pub operation_id: String,
    pub spoken_language: String,
    pub writing_mode: String,
    pub device_name_hint: Option<String>,
    pub dictionary_entries: Vec<DictionaryEntry>,
}

pub enum TinyAsrEvent {
    RecordingStarted { op_id: String, writing_mode: String },
    AudioLevel { op_id: String, rms: f64, peak: f64, elapsed_ms: u64, is_speech: bool },
    LivePartial { op_id: String, partial_text: String },
    RecordingWarning { op_id: String, code: String, message: String },
    RecordingStopped { op_id: String, bytes_captured: usize },
    Completed { op_id: String, transcript: String, detected_language: String, duration_ms: u64, model_id: String },
    Cancelled { op_id: String },
    Error { op_id: String, code: String, message: String },
}

struct ActiveSession {
    op_id: String,
    stop_flag: Arc<AtomicBool>,
    cancel_flag: Arc<AtomicBool>,
}

pub struct TinyAsrEngine {
    pub manager: Arc<TinyAsrManager>,
    loaded_pack: Mutex<Option<(String, Arc<tinyasr::Models>)>>,
    loaded_lid: Mutex<Option<Arc<tinyasr::lid::Model>>>,
    active: Mutex<Option<ActiveSession>>,
}

impl TinyAsrEngine {
    pub fn new(manager: Arc<TinyAsrManager>) -> Self {
        Self {
            manager,
            loaded_pack: Mutex::new(None),
            loaded_lid: Mutex::new(None),
            active: Mutex::new(None),
        }
    }

    pub fn active_pack_id(&self) -> Option<String> {
        self.loaded_pack
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|(id, _)| id.clone()))
    }

    pub fn is_recording(&self) -> bool {
        self.active.lock().map(|g| g.is_some()).unwrap_or(false)
    }

    /// Release loaded TinyASR model & LID weights from RAM (~120 MiB).
    pub fn unload(&self) {
        if let Ok(mut g) = self.loaded_pack.lock() {
            *g = None;
        }
        if let Ok(mut g) = self.loaded_lid.lock() {
            *g = None;
        }
    }

    fn recommended_threads() -> usize {
        std::thread::available_parallelism()
            .map(|n| n.get().clamp(1, 4))
            .unwrap_or(2)
    }

    fn load_pack(&self, pack_id: &str) -> Result<Arc<tinyasr::Models>, String> {
        {
            let guard = self.loaded_pack.lock().map_err(|_| "tinyasr lock poisoned".to_string())?;
            if let Some((ref loaded_id, ref models)) = *guard {
                if loaded_id == pack_id {
                    return Ok(Arc::clone(models));
                }
            }
        }
        let Some(pack_path) = self.manager.pack_path(pack_id) else {
            return Err(format!("Unknown TinyASR pack '{pack_id}'."));
        };
        let vad_path = self.manager.vad_path();
        if !pack_path.is_file() || !vad_path.is_file() {
            return Err(format!(
                "TinyASR pack '{pack_id}' is not downloaded yet. Open Settings → Transcription to download it."
            ));
        }

        let mut models = tinyasr::Models::load_file(&pack_path, &vad_path)
            .map_err(|e| format!("Failed to load TinyASR model '{pack_id}': {e}"))?;
        models.set_threads(Self::recommended_threads());
        let arc = Arc::new(models);
        if let Ok(mut guard) = self.loaded_pack.lock() {
            *guard = Some((pack_id.to_string(), Arc::clone(&arc)));
        }
        Ok(arc)
    }

    fn load_lid(&self) -> Option<Arc<tinyasr::lid::Model>> {
        {
            if let Ok(guard) = self.loaded_lid.lock() {
                if let Some(ref lid) = *guard {
                    return Some(Arc::clone(lid));
                }
            }
        }
        let lid_path = self.manager.lid_path();
        if !lid_path.is_file() {
            return None;
        }
        let mut lid = tinyasr::lid::Model::from_file(&lid_path).ok()?;
        let vad_path = self.manager.vad_path();
        if let Ok(vad_bytes) = std::fs::read(&vad_path) {
            let _ = lid.set_vad(&vad_bytes);
        }
        lid.set_threads(Self::recommended_threads());
        let arc = Arc::new(lid);
        if let Ok(mut guard) = self.loaded_lid.lock() {
            *guard = Some(Arc::clone(&arc));
        }
        Some(arc)
    }

    fn pick_input_device(name_hint: Option<&str>) -> Result<cpal::Device, String> {
        let host = cpal::default_host();
        if let Some(hint) = name_hint.map(str::trim).filter(|s| !s.is_empty()) {
            let hint_lc = hint.to_ascii_lowercase();
            if let Ok(devices) = host.input_devices() {
                let mut substring_match: Option<cpal::Device> = None;
                for dev in devices {
                    if let Ok(name) = dev.name() {
                        let name_lc = name.to_ascii_lowercase();
                        if name_lc == hint_lc {
                            return Ok(dev);
                        }
                        if substring_match.is_none() && name_lc.contains(&hint_lc) {
                            substring_match = Some(dev);
                        }
                    }
                }
                if let Some(dev) = substring_match {
                    return Ok(dev);
                }
            }
        }
        host.default_input_device()
            .ok_or_else(|| "No microphone input device found.".to_string())
    }

    fn resolve_initial_language(
        &self,
        spoken_lang: &str,
        installed: &[String],
    ) -> Result<Option<(String, String)>, String> {
        if installed.is_empty() || !self.manager.is_vad_installed() {
            return Err(
                "No TinyASR language pack is downloaded yet. Open Settings → Transcription → TinyASR Packs to download one."
                    .to_string(),
            );
        }
        let norm = spoken_lang.trim().to_ascii_lowercase();
        if !norm.is_empty() && norm != "auto" {
            let Some((pack, code)) = find_pack_for_lang(installed, &norm) else {
                return Err(format!(
                    "No installed TinyASR pack supports '{spoken_lang}'. Download the matching pack in Settings → Transcription."
                ));
            };
            return Ok(Some((pack.pack_id.to_string(), code)));
        }

        // Auto-detect: if tinylid is available and >1 language is installed, defer detection
        // until ~1.5s of speech arrives so we pick the right pack & language accurately.
        let langs = installed_languages(installed);
        if langs.len() == 1 {
            let (pack, code) = find_pack_for_lang(installed, &langs[0])
                .expect("installed language belongs to pack");
            return Ok(Some((pack.pack_id.to_string(), code)));
        }
        if !self.manager.is_lid_installed() {
            // Without tinylid, default cleanly to English if installed, else first installed pack/lang.
            if let Some((pack, code)) = find_pack_for_lang(installed, "en") {
                return Ok(Some((pack.pack_id.to_string(), code)));
            }
            let first = find_pack(&installed[0]).expect("installed pack exists");
            return Ok(Some((first.pack_id.to_string(), first.languages[0].to_string())));
        }
        Ok(None)
    }

    pub fn start_recording<F>(
        self: &Arc<Self>,
        cfg: TinyAsrSessionConfig,
        on_event: F,
    ) -> Result<(), String>
    where
        F: Fn(TinyAsrEvent) + Send + Sync + 'static,
    {
        {
            let active = self.active.lock().map_err(|_| "tinyasr lock poisoned".to_string())?;
            if active.is_some() {
                return Err("TinyASR recording is already active.".to_string());
            }
        }

        let installed = self.manager.installed_pack_ids();
        let resolved_initial = self.resolve_initial_language(&cfg.spoken_language, &installed)?;
        // Eagerly validate/load model when language is already known so errors fail fast on start.
        let preloaded = if let Some((ref pid, ref lang)) = resolved_initial {
            Some((pid.clone(), lang.clone(), self.load_pack(pid)?))
        } else {
            None
        };

        let device = Self::pick_input_device(cfg.device_name_hint.as_deref())?;
        let supported = device
            .default_input_config()
            .map_err(|e| format!("Could not read microphone configuration: {e}"))?;
        let src_rate = supported.sample_rate().0;
        let src_channels = supported.channels() as usize;
        let sample_format = supported.sample_format();
        let stream_config: StreamConfig = supported.into();

        let stop_flag = Arc::new(AtomicBool::new(false));
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let err_cb = Arc::new(on_event);
        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<(), String>>(1);

        {
            let mut active = self.active.lock().map_err(|_| "tinyasr lock poisoned".to_string())?;
            *active = Some(ActiveSession {
                op_id: cfg.operation_id.clone(),
                stop_flag: Arc::clone(&stop_flag),
                cancel_flag: Arc::clone(&cancel_flag),
            });
        }

        let engine_ref = Arc::clone(self);
        let stop_w = Arc::clone(&stop_flag);
        let cancel_w = Arc::clone(&cancel_flag);
        let op_id = cfg.operation_id.clone();
        let mode = cfg.writing_mode.clone();
        let dict_phrases: Vec<String> = cfg
            .dictionary_entries
            .iter()
            .filter(|e| e.enabled && !e.preferred_term.trim().is_empty())
            .take(32)
            .map(|e| e.preferred_term.trim().to_string())
            .collect();

        thread::Builder::new()
            .name("jusyap-tinyasr-session".to_string())
            .spawn(move || {
                // Build & keep `cpal::Stream` strictly on this worker thread (it is `!Send` on Windows/macOS).
                let (tx, rx) = mpsc::sync_channel::<Vec<f32>>(128);
                let tx_cb = tx.clone();
                let cancel_cb = Arc::clone(&cancel_w);
                let err_cb_stream = Arc::clone(&err_cb);
                let op_id_stream = op_id.clone();

                let push_samples = move |mono: Vec<f32>| {
                    if cancel_cb.load(Ordering::Relaxed) || mono.is_empty() {
                        return;
                    }
                    let resampled = if src_rate == TARGET_SAMPLE_RATE {
                        mono
                    } else {
                        tinyasr::lid::resample(&mono, src_rate, TARGET_SAMPLE_RATE)
                    };
                    let _ = tx_cb.try_send(resampled);
                };

                let stream_res = match sample_format {
                    SampleFormat::F32 => device.build_input_stream(
                        &stream_config,
                        move |data: &[f32], _| {
                            push_samples(downmix_f32(data, src_channels));
                        },
                        move |err| {
                            err_cb_stream(TinyAsrEvent::Error {
                                op_id: op_id_stream.clone(),
                                code: "AUDIO_DEVICE_ERROR".to_string(),
                                message: format!("Microphone stream error: {err}"),
                            });
                        },
                        None,
                    ),
                    SampleFormat::I16 => device.build_input_stream(
                        &stream_config,
                        move |data: &[i16], _| {
                            let f: Vec<f32> = data.iter().map(|&s| s as f32 / 32768.0).collect();
                            push_samples(downmix_f32(&f, src_channels));
                        },
                        move |err| {
                            err_cb_stream(TinyAsrEvent::Error {
                                op_id: op_id_stream.clone(),
                                code: "AUDIO_DEVICE_ERROR".to_string(),
                                message: format!("Microphone stream error: {err}"),
                            });
                        },
                        None,
                    ),
                    SampleFormat::U16 => device.build_input_stream(
                        &stream_config,
                        move |data: &[u16], _| {
                            let f: Vec<f32> = data.iter().map(|&s| (s as f32 - 32768.0) / 32768.0).collect();
                            push_samples(downmix_f32(&f, src_channels));
                        },
                        move |err| {
                            err_cb_stream(TinyAsrEvent::Error {
                                op_id: op_id_stream.clone(),
                                code: "AUDIO_DEVICE_ERROR".to_string(),
                                message: format!("Microphone stream error: {err}"),
                            });
                        },
                        None,
                    ),
                    other => {
                        let _ = ready_tx.send(Err(format!("Unsupported microphone sample format: {other:?}")));
                        return;
                    }
                };

                let stream = match stream_res {
                    Ok(s) => s,
                    Err(e) => {
                        let _ = ready_tx.send(Err(format!("Failed to open microphone: {e}")));
                        return;
                    }
                };
                if let Err(e) = stream.play() {
                    let _ = ready_tx.send(Err(format!("Failed to start microphone capture: {e}")));
                    return;
                }
                drop(tx);
                let _ = ready_tx.send(Ok(()));

                err_cb(TinyAsrEvent::RecordingStarted {
                    op_id: op_id.clone(),
                    writing_mode: mode,
                });

                let started = Instant::now();
                let mut total_samples: usize = 0;
                let mut soft_warned = false;
                let mut last_level = Instant::now();
                let mut last_partial = String::new();
                let mut committed_words: Vec<tinyasr::Word> = Vec::new();
                let mut replaced_words: Option<Vec<tinyasr::Word>> = None;
                let mut lid_buf: Vec<f32> = Vec::new();
                let mut active_pack_id = preloaded.as_ref().map(|(pid, _, _)| pid.clone());
                let mut active_lang = preloaded.as_ref().map(|(_, lang, _)| lang.clone());
                let mut active_models = preloaded.map(|(_, _, m)| m);

                // We hold the loaded Arc<Models> alive for the full worker loop so `Session<'_>`
                // never borrows across mutex guards.
                let mut pending_audio: Vec<f32> = Vec::new();
                let mut cancelled = false;

                // Phase 1: Receive audio until stop/cancel/hard-limit, running LID once if needed.
                let handle_events = |events: Vec<tinyasr::Event>,
                                     committed: &mut Vec<tinyasr::Word>,
                                     replaced: &mut Option<Vec<tinyasr::Word>>,
                                     last_p: &mut String,
                                     cb: &dyn Fn(TinyAsrEvent)| {
                    for ev in events {
                        match ev {
                            tinyasr::Event::Commit(words) => committed.extend(words),
                            tinyasr::Event::Replace(words) => *replaced = Some(words),
                            tinyasr::Event::Partial { open, tail } => {
                                let mut combined = Vec::with_capacity(open.len() + tail.len());
                                combined.extend(open);
                                combined.extend(tail);
                                let text = join_words(&combined);
                                let committed_text = join_words(committed);
                                let full_preview = if committed_text.is_empty() {
                                    text
                                } else if text.is_empty() {
                                    committed_text
                                } else {
                                    format!("{committed_text} {text}")
                                };
                                if full_preview != *last_p {
                                    *last_p = full_preview.clone();
                                    cb(TinyAsrEvent::LivePartial {
                                        op_id: op_id.clone(),
                                        partial_text: full_preview,
                                    });
                                }
                            }
                            tinyasr::Event::Eou { .. } => {}
                        }
                    }
                };

                let mut stream_opt = Some(stream);
                let mut final_error: Option<String> = None;

                // Determine model/lang before starting live streaming loop if auto-detecting.
                while active_models.is_none() {
                    if cancel_w.load(Ordering::SeqCst) {
                        cancelled = true;
                        break;
                    }
                    match rx.recv_timeout(Duration::from_millis(50)) {
                        Ok(chunk) => {
                            emit_level_if_due(&chunk, &mut total_samples, &mut soft_warned, &mut last_level, &op_id, &*err_cb);
                            lid_buf.extend_from_slice(&chunk);
                            let enough = lid_buf.len() >= LID_BUFFER_SAMPLES;
                            if enough || stop_w.load(Ordering::SeqCst) {
                                let candidates = installed_languages(&installed);
                                let chosen = engine_ref
                                    .load_lid()
                                    .and_then(|lid| {
                                        let refs: Vec<&str> = candidates.iter().map(String::as_str).collect();
                                        lid.detect(&lid_buf, &refs)
                                    })
                                    .map(|(lang, _)| lang)
                                    .or_else(|| {
                                        if candidates.iter().any(|c| c == "en") {
                                            Some("en".to_string())
                                        } else {
                                            candidates.first().cloned()
                                        }
                                    });
                                if let Some(lang_code) = chosen {
                                    if let Some((pack, matched)) = find_pack_for_lang(&installed, &lang_code) {
                                        match engine_ref.load_pack(pack.pack_id) {
                                            Ok(m) => {
                                                active_pack_id = Some(pack.pack_id.to_string());
                                                active_lang = Some(matched);
                                                active_models = Some(m);
                                                pending_audio.append(&mut lid_buf);
                                                if stop_w.load(Ordering::SeqCst) {
                                                    drop(stream_opt.take());
                                                }
                                            }
                                            Err(err) => {
                                                final_error = Some(err);
                                                break;
                                            }
                                        }
                                    }
                                } else {
                                    final_error = Some("No installed TinyASR language pack available.".to_string());
                                    break;
                                }
                            }
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            if stop_w.load(Ordering::SeqCst) {
                                break;
                            }
                        }
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                }

                // Phase 2: Stream audio directly into `tinyasr::Session::push` + finalize with `finish`.
                if !cancelled && final_error.is_none() {
                    if let (Some(models), Some(lang)) = (active_models.as_ref(), active_lang.as_deref()) {
                        match init_tinyasr_session(models, lang, &dict_phrases) {
                            Ok(mut session) => {
                                if !pending_audio.is_empty() {
                                    let evs = session.push(&pending_audio);
                                    pending_audio.clear();
                                    handle_events(evs, &mut committed_words, &mut replaced_words, &mut last_partial, &*err_cb);
                                }
                                loop {
                                    if cancel_w.load(Ordering::SeqCst) {
                                        cancelled = true;
                                        break;
                                    }
                                    if stop_w.load(Ordering::SeqCst) {
                                        // Drop stream immediately so no new audio arrives, drain buffered chunks.
                                        drop(stream_opt.take());
                                        while let Ok(chunk) = rx.try_recv() {
                                            if cancel_w.load(Ordering::SeqCst) {
                                                cancelled = true;
                                                break;
                                            }
                                            let evs = session.push(&chunk);
                                            handle_events(evs, &mut committed_words, &mut replaced_words, &mut last_partial, &*err_cb);
                                        }
                                        break;
                                    }
                                    if total_samples >= HARD_LIMIT_SAMPLES {
                                        err_cb(TinyAsrEvent::RecordingWarning {
                                            op_id: op_id.clone(),
                                            code: "RECORDING_LIMIT_REACHED".to_string(),
                                            message: "Hard recording limit reached. Processing captured audio.".to_string(),
                                        });
                                        break;
                                    }
                                    match rx.recv_timeout(Duration::from_millis(50)) {
                                        Ok(chunk) => {
                                            emit_level_if_due(&chunk, &mut total_samples, &mut soft_warned, &mut last_level, &op_id, &*err_cb);
                                            let evs = session.push(&chunk);
                                            handle_events(evs, &mut committed_words, &mut replaced_words, &mut last_partial, &*err_cb);
                                        }
                                        Err(mpsc::RecvTimeoutError::Timeout) => {
                                            if stop_w.load(Ordering::SeqCst) {
                                                // Drop stream so no new audio arrives, drain buffered chunks.
                                                drop(stream_opt.take());
                                                while let Ok(chunk) = rx.try_recv() {
                                                    if cancel_w.load(Ordering::SeqCst) {
                                                        cancelled = true;
                                                        break;
                                                    }
                                                    let evs = session.push(&chunk);
                                                    handle_events(evs, &mut committed_words, &mut replaced_words, &mut last_partial, &*err_cb);
                                                }
                                                break;
                                            }
                                        }
                                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                                    }
                                }
                                drop(stream_opt.take());
                                if !cancelled {
                                    err_cb(TinyAsrEvent::RecordingStopped {
                                        op_id: op_id.clone(),
                                        bytes_captured: total_samples * 2,
                                    });
                                    let fin_evs = session.finish();
                                    handle_events(fin_evs, &mut committed_words, &mut replaced_words, &mut last_partial, &*err_cb);
                                }
                            }
                            Err(err) => {
                                final_error = Some(err);
                            }
                        }
                    }
                }

                drop(stream_opt.take());
                lid_buf.clear();
                pending_audio.clear();

                // Clear active slot before emitting terminal event so follow-up recordings work instantly.
                if let Ok(mut active) = engine_ref.active.lock() {
                    if active.as_ref().map(|a| a.op_id.as_str()) == Some(op_id.as_str()) {
                        *active = None;
                    }
                }

                if cancelled {
                    err_cb(TinyAsrEvent::Cancelled { op_id });
                    return;
                }
                if let Some(err) = final_error {
                    err_cb(TinyAsrEvent::Error {
                        op_id,
                        code: "TRANSCRIPTION_FAILED".to_string(),
                        message: err,
                    });
                    return;
                }

                let final_words = replaced_words.as_deref().unwrap_or(&committed_words);
                let transcript = join_words(final_words);
                let duration_ms = started.elapsed().as_millis() as u64;
                err_cb(TinyAsrEvent::Completed {
                    op_id,
                    transcript,
                    detected_language: active_lang.unwrap_or_else(|| "en".to_string()),
                    duration_ms,
                    model_id: active_pack_id.unwrap_or_else(|| "tinyasr".to_string()),
                });
            })
            .map_err(|e| {
                if let Ok(mut active) = self.active.lock() {
                    if active.as_ref().map(|a| a.op_id.as_str()) == Some(cfg.operation_id.as_str()) {
                        *active = None;
                    }
                }
                format!("Could not spawn TinyASR session thread: {e}")
            })?;

        match ready_rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(())) => Ok(()),
            Ok(Err(err)) => {
                if let Ok(mut active) = self.active.lock() {
                    if active.as_ref().map(|a| a.op_id.as_str()) == Some(cfg.operation_id.as_str()) {
                        *active = None;
                    }
                }
                Err(err)
            }
            Err(_) => {
                if let Ok(mut active) = self.active.lock() {
                    if active.as_ref().map(|a| a.op_id.as_str()) == Some(cfg.operation_id.as_str()) {
                        *active = None;
                    }
                }
                Err("Timed out opening microphone for TinyASR.".to_string())
            }
        }
    }

    pub fn stop_recording(&self, op_id: &str) -> bool {
        if let Ok(active) = self.active.lock() {
            if let Some(ref s) = *active {
                if s.op_id == op_id {
                    s.stop_flag.store(true, Ordering::SeqCst);
                    return true;
                }
            }
        }
        false
    }

    pub fn cancel_recording(&self, op_id: &str) -> bool {
        if let Ok(active) = self.active.lock() {
            if let Some(ref s) = *active {
                if s.op_id == op_id {
                    s.cancel_flag.store(true, Ordering::SeqCst);
                    s.stop_flag.store(true, Ordering::SeqCst);
                    return true;
                }
            }
        }
        false
    }

    pub fn stop_active(&self) -> bool {
        if let Ok(active) = self.active.lock() {
            if let Some(ref s) = *active {
                s.stop_flag.store(true, Ordering::SeqCst);
                return true;
            }
        }
        false
    }

    pub fn cancel_active(&self) {
        if let Ok(active) = self.active.lock() {
            if let Some(ref s) = *active {
                s.cancel_flag.store(true, Ordering::SeqCst);
                s.stop_flag.store(true, Ordering::SeqCst);
            }
        }
    }
}

fn init_tinyasr_session<'m>(
    models: &'m tinyasr::Models,
    lang: &str,
    dict_phrases: &[String],
) -> Result<tinyasr::Session<'m>, String> {
    let mut sess = tinyasr::Session::new(
        models,
        lang,
        tinyasr::Options {
            beam: tinyasr::DEFAULT_BEAM,
            ..Default::default()
        },
    )?;
    if !dict_phrases.is_empty() {
        let refs: Vec<&str> = dict_phrases.iter().map(String::as_str).collect();
        sess.set_context_phrases(&refs, tinyasr::DEFAULT_CONTEXT_SCORE);
    }
    Ok(sess)
}

fn downmix_f32(data: &[f32], channels: usize) -> Vec<f32> {
    if channels <= 1 {
        return data.to_vec();
    }
    let frames = data.len() / channels;
    let mut out = Vec::with_capacity(frames);
    for frame in data.chunks_exact(channels) {
        let sum: f32 = frame.iter().copied().sum();
        out.push(sum / channels as f32);
    }
    out
}

fn emit_level_if_due(
    chunk: &[f32],
    total_samples: &mut usize,
    soft_warned: &mut bool,
    last_level: &mut Instant,
    op_id: &str,
    cb: &dyn Fn(TinyAsrEvent),
) {
    *total_samples = total_samples.saturating_add(chunk.len());
    if !*soft_warned && *total_samples >= SOFT_LIMIT_SAMPLES {
        *soft_warned = true;
        cb(TinyAsrEvent::RecordingWarning {
            op_id: op_id.to_string(),
            code: "SOFT_LIMIT_REACHED".to_string(),
            message: "Soft recording limit reached. Recording continues until stopped or hard limit.".to_string(),
        });
    }
    if last_level.elapsed() >= Duration::from_millis(65) && !chunk.is_empty() {
        *last_level = Instant::now();
        let mut sum_sq = 0.0f64;
        let mut peak = 0.0f64;
        for &s in chunk {
            let sf = s as f64;
            sum_sq += sf * sf;
            let a = sf.abs();
            if a > peak {
                peak = a;
            }
        }
        let rms = (sum_sq / chunk.len() as f64).sqrt().min(1.0);
        let peak = peak.min(1.0);
        let elapsed_ms = (*total_samples as u64 * 1000) / TARGET_SAMPLE_RATE as u64;
        cb(TinyAsrEvent::AudioLevel {
            op_id: op_id.to_string(),
            rms: (rms * 10_000.0).round() / 10_000.0,
            peak: (peak * 10_000.0).round() / 10_000.0,
            elapsed_ms,
            is_speech: rms >= 0.015,
        });
    }
}

/// Convert a `TinyAsrEvent` into a standard `ipc://event` JSON payload matching IPC v1.0.0.
pub fn to_ipc_event_json(event: &str, op_id: &str, payload: serde_json::Value) -> serde_json::Value {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    json!({
        "protocol_version": crate::ipc::IPC_PROTOCOL_VERSION,
        "kind": "event",
        "event": event,
        "operation_id": op_id,
        "payload": payload,
        "timestamp_ms": ts
    })
}
