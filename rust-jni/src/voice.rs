use std::collections::VecDeque;
use std::f32::consts::PI;
use std::fmt::Write;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Once};

use tinyasr::{Event, Models, Options, Session, Word};

const SAMPLE_RATE_HZ: f32 = 16_000.0;
const ISOLATOR_FRAME_SAMPLES: usize = 512; // 32 ms Silero hop at 16 kHz
const STRONG_PRE_ROLL_FRAMES: usize = 8; // 256 ms pre-roll
const STRONG_HANGOVER_FRAMES: usize = 10; // 320 ms hangover
const STRONG_MIN_ONSET_RMS: f32 = 0.012;
const STRONG_MIN_HOLD_RMS: f32 = 0.008;
const STRONG_ONSET_SNR_MULT: f32 = 3.2;
const STRONG_HOLD_SNR_MULT: f32 = 2.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VoiceIsolationMode {
    Off = 0,
    Balanced = 1,
    Strong = 2,
}

impl VoiceIsolationMode {
    pub fn from_i32(raw: i32) -> Self {
        match raw {
            0 => Self::Off,
            2 => Self::Strong,
            _ => Self::Balanced,
        }
    }
}

pub struct FirstOrderHpf {
    alpha: f32,
    prev_x: f32,
    prev_y: f32,
}

impl FirstOrderHpf {
    pub fn new(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        let rc = 1.0 / (2.0 * PI * cutoff_hz.max(1.0));
        let dt = 1.0 / sample_rate_hz.max(1.0);
        let alpha = rc / (rc + dt);
        Self {
            alpha,
            prev_x: 0.0,
            prev_y: 0.0,
        }
    }

    pub fn process_slice(&mut self, input: &[f32], output: &mut Vec<f32>) {
        output.clear();
        output.reserve(input.len());
        for &x in input {
            let y = self.alpha * (self.prev_y + x - self.prev_x);
            self.prev_x = x;
            self.prev_y = y;
            output.push(y);
        }
    }
}

pub struct VoiceIsolator {
    hpf_balanced: FirstOrderHpf,
    hpf_strong: FirstOrderHpf,
    noise_floor_rms: f32,
    in_speech: bool,
    hangover_remaining: usize,
    pre_roll: VecDeque<Vec<f32>>,
    scratch: Vec<f32>,
}

impl VoiceIsolator {
    pub fn new() -> Self {
        Self {
            hpf_balanced: FirstOrderHpf::new(80.0, SAMPLE_RATE_HZ),
            hpf_strong: FirstOrderHpf::new(100.0, SAMPLE_RATE_HZ),
            noise_floor_rms: 0.006,
            in_speech: false,
            hangover_remaining: 0,
            pre_roll: VecDeque::with_capacity(STRONG_PRE_ROLL_FRAMES + 1),
            scratch: Vec::with_capacity(ISOLATOR_FRAME_SAMPLES * 2),
        }
    }

    pub fn process_chunk<F>(&mut self, mode: VoiceIsolationMode, pcm: &[f32], mut emit: F)
    where
        F: FnMut(&[f32]),
    {
        match mode {
            VoiceIsolationMode::Off => emit(pcm),
            VoiceIsolationMode::Balanced => {
                // Gentle 80 Hz HPF only; zero amplitude/SNR gate so quiet whispers stay intact.
                self.hpf_balanced.process_slice(pcm, &mut self.scratch);
                emit(&self.scratch);
            }
            VoiceIsolationMode::Strong => {
                for sub in pcm.chunks(ISOLATOR_FRAME_SAMPLES) {
                    self.hpf_strong.process_slice(sub, &mut self.scratch);
                    let rms = compute_rms(&self.scratch);

                    if !self.in_speech {
                        let onset_thresh =
                            STRONG_MIN_ONSET_RMS.max(self.noise_floor_rms * STRONG_ONSET_SNR_MULT);
                        if rms >= onset_thresh {
                            self.in_speech = true;
                            self.hangover_remaining = STRONG_HANGOVER_FRAMES;
                            while let Some(prev) = self.pre_roll.pop_front() {
                                emit(&prev);
                            }
                            emit(&self.scratch);
                        } else {
                            // Slow ambient EMA on non-speech frames only (fast drop, gentle rise).
                            let ema = if rms < self.noise_floor_rms { 0.15 } else { 0.03 };
                            self.noise_floor_rms =
                                (self.noise_floor_rms * (1.0 - ema) + rms * ema).clamp(0.001, 0.05);
                            if self.pre_roll.len() >= STRONG_PRE_ROLL_FRAMES {
                                self.pre_roll.pop_front();
                            }
                            self.pre_roll.push_back(self.scratch.clone());
                            let silence = vec![0.0f32; self.scratch.len()];
                            emit(&silence);
                        }
                    } else {
                        emit(&self.scratch);
                        let hold_thresh =
                            STRONG_MIN_HOLD_RMS.max(self.noise_floor_rms * STRONG_HOLD_SNR_MULT);
                        if rms >= hold_thresh {
                            self.hangover_remaining = STRONG_HANGOVER_FRAMES;
                        } else if self.hangover_remaining > 0 {
                            self.hangover_remaining -= 1;
                        } else {
                            self.in_speech = false;
                        }
                    }
                }
            }
        }
    }
}

fn compute_rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f32 = samples.iter().map(|&s| s * s).sum();
    (sum_sq / samples.len() as f32).sqrt()
}

pub struct VoiceEngineHolder {
    pub models: Arc<Models>,
    pub big_cpus: Vec<usize>,
    pub isolation_mode: Arc<AtomicI32>,
}

pub struct VoiceSessionHolder {
    // Field order matters: `session` borrows `models` and must drop before `_models`.
    pub session: Session<'static>,
    pub _models: Arc<Models>,
    pub big_cpus: Vec<usize>,
    pub pinned: Once,
    pub isolation_mode: Arc<AtomicI32>,
    pub isolator: VoiceIsolator,
}

impl VoiceEngineHolder {
    pub fn load(voice_pack_path: &str, vad_path: &str, requested_threads: i32) -> Result<Self, String> {
        let big_cpus = detect_big_cpus();
        let requested = if requested_threads <= 0 {
            2
        } else {
            requested_threads as usize
        };
        let effective_threads = if big_cpus.is_empty() {
            requested.clamp(1, 4)
        } else {
            requested.min(big_cpus.len()).max(1)
        };

        let mut models = Models::load_file(voice_pack_path, vad_path)
            .map_err(|e| format!("Failed to load voice resources: {e}"))?;
        models.set_threads(effective_threads);

        Ok(Self {
            models: Arc::new(models),
            big_cpus,
            isolation_mode: Arc::new(AtomicI32::new(VoiceIsolationMode::Balanced as i32)),
        })
    }

    pub fn set_isolation_mode(&self, mode: i32) {
        self.isolation_mode
            .store(VoiceIsolationMode::from_i32(mode) as i32, Ordering::Relaxed);
    }

    pub fn new_session(&self, language: &str, beam_size: i32) -> Result<VoiceSessionHolder, String> {
        let models_arc = Arc::clone(&self.models);
        // SAFETY: `VoiceSessionHolder` owns `_models: Arc<Models>` and declares `session`
        // before `_models`, guaranteeing `session` drops before the Arc is released.
        let models_static: &'static Models = unsafe { &*(Arc::as_ptr(&models_arc)) };

        let mut opt = Options::default();
        if beam_size > 0 {
            opt.beam = beam_size as usize;
        }

        let session = Session::new(models_static, language, opt)
            .map_err(|e| format!("Failed to start voice session: {e}"))?;

        Ok(VoiceSessionHolder {
            session,
            _models: models_arc,
            big_cpus: self.big_cpus.clone(),
            pinned: Once::new(),
            isolation_mode: Arc::clone(&self.isolation_mode),
            isolator: VoiceIsolator::new(),
        })
    }
}

impl VoiceSessionHolder {
    pub fn push(&mut self, pcm: &[f32]) -> String {
        let cpus = &self.big_cpus;
        self.pinned.call_once(|| pin_current_thread(cpus));
        let mode = VoiceIsolationMode::from_i32(self.isolation_mode.load(Ordering::Relaxed));
        let mut all_events: Vec<Event> = Vec::new();
        let session = &mut self.session;
        self.isolator.process_chunk(mode, pcm, |slice| {
            let mut events = session.push(slice);
            all_events.append(&mut events);
        });
        events_to_json(&all_events)
    }

    pub fn finish(&mut self) -> String {
        let cpus = &self.big_cpus;
        self.pinned.call_once(|| pin_current_thread(cpus));
        let events = self.session.finish();
        events_to_json(&events)
    }
}

pub fn detect_big_cpus() -> Vec<usize> {
    let mut freqs: Vec<(usize, u64)> = Vec::new();
    for cpu in 0..32 {
        let path = format!("/sys/devices/system/cpu/cpu{cpu}/cpufreq/cpuinfo_max_freq");
        let Ok(raw) = std::fs::read_to_string(&path) else {
            if cpu > 0 && !freqs.is_empty() && cpu > freqs.last().map_or(0, |(id, _)| *id) + 4 {
                break;
            }
            continue;
        };
        if let Ok(khz) = raw.trim().parse::<u64>() {
            freqs.push((cpu, khz));
        }
    }
    if freqs.is_empty() {
        return Vec::new();
    }
    let min_khz = freqs.iter().map(|(_, f)| *f).min().unwrap_or(0);
    let max_khz = freqs.iter().map(|(_, f)| *f).max().unwrap_or(0);
    if max_khz > min_khz {
        freqs
            .into_iter()
            .filter(|(_, f)| *f > min_khz)
            .map(|(cpu, _)| cpu)
            .collect()
    } else {
        freqs.into_iter().map(|(cpu, _)| cpu).collect()
    }
}

#[cfg(any(target_os = "android", target_os = "linux"))]
fn pin_current_thread(cpus: &[usize]) {
    if cpus.is_empty() {
        return;
    }
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        libc::CPU_ZERO(&mut set);
        for &cpu in cpus {
            if cpu < libc::CPU_SETSIZE as usize {
                libc::CPU_SET(cpu, &mut set);
            }
        }
        let _ = libc::sched_setaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &set);
    }
}

#[cfg(not(any(target_os = "android", target_os = "linux")))]
fn pin_current_thread(_cpus: &[usize]) {}

fn push_json_escaped(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_words_json(out: &mut String, words: &[Word]) {
    out.push('[');
    for (i, w) in words.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"text\":");
        push_json_escaped(out, &w.text);
        if w.join {
            out.push_str(",\"join\":true}");
        } else {
            out.push('}');
        }
    }
    out.push(']');
}

pub fn events_to_json(events: &[Event]) -> String {
    if events.is_empty() {
        return String::new();
    }
    let mut out = String::with_capacity(256);
    out.push('[');
    for (i, ev) in events.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        match ev {
            Event::Commit(words) => {
                out.push_str("{\"type\":\"commit\",\"words\":");
                push_words_json(&mut out, words);
                out.push('}');
            }
            Event::Replace(words) => {
                out.push_str("{\"type\":\"replace\",\"words\":");
                push_words_json(&mut out, words);
                out.push('}');
            }
            Event::Partial { open, tail } => {
                out.push_str("{\"type\":\"partial\",\"open\":");
                push_words_json(&mut out, open);
                out.push_str(",\"tail\":");
                push_words_json(&mut out, tail);
                out.push('}');
            }
            Event::Eou { at, p } => {
                let _ = write!(out, "{{\"type\":\"eou\",\"at\":{at:.2},\"p\":{p:.3}}}");
            }
        }
    }
    out.push(']');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_escaping_handles_quotes_and_controls() {
        let mut buf = String::new();
        push_json_escaped(&mut buf, "a\"b\\c\n\u{0007}");
        assert_eq!(buf, "\"a\\\"b\\\\c\\n\\u0007\"");
    }

    #[test]
    fn empty_events_returns_empty_string() {
        assert_eq!(events_to_json(&[]), "");
    }

    #[test]
    fn voice_isolation_hpf_removes_dc_and_low_rumble_while_preserving_speech() {
        let mut hpf = FirstOrderHpf::new(80.0, SAMPLE_RATE_HZ);
        let mut out = Vec::new();

        // Constant DC offset should settle toward zero.
        let dc = vec![0.5f32; 4000];
        hpf.process_slice(&dc, &mut out);
        let dc_tail_rms = compute_rms(&out[3200..]);
        assert!(dc_tail_rms < 0.005, "DC tail RMS was {dc_tail_rms}");

        // 30 Hz rumble must be heavily attenuated compared to original amplitude.
        let mut hpf_rumble = FirstOrderHpf::new(100.0, SAMPLE_RATE_HZ);
        let rumble: Vec<f32> = (0..4000)
            .map(|n| (2.0 * PI * 30.0 * n as f32 / SAMPLE_RATE_HZ).sin())
            .collect();
        hpf_rumble.process_slice(&rumble, &mut out);
        let rumble_ratio = compute_rms(&out[1600..]) / compute_rms(&rumble[1600..]);
        assert!(rumble_ratio < 0.40, "30 Hz rumble ratio was {rumble_ratio}");

        // 800 Hz speech tone must keep >95% amplitude in Balanced 80 Hz HPF.
        let mut hpf_speech = FirstOrderHpf::new(80.0, SAMPLE_RATE_HZ);
        let speech: Vec<f32> = (0..4000)
            .map(|n| 0.2 * (2.0 * PI * 800.0 * n as f32 / SAMPLE_RATE_HZ).sin())
            .collect();
        hpf_speech.process_slice(&speech, &mut out);
        let speech_ratio = compute_rms(&out[1600..]) / compute_rms(&speech[1600..]);
        assert!(speech_ratio > 0.95, "800 Hz preservation ratio was {speech_ratio}");
    }

    #[test]
    fn balanced_keeps_quiet_whispers_while_strong_gates_low_ambient_noise() {
        let mut balanced = VoiceIsolator::new();
        let whisper: Vec<f32> = (0..1024)
            .map(|n| 0.006 * (2.0 * PI * 500.0 * n as f32 / SAMPLE_RATE_HZ).sin())
            .collect();
        let mut bal_out = Vec::new();
        balanced.process_chunk(VoiceIsolationMode::Balanced, &whisper, |s| {
            bal_out.extend_from_slice(s);
        });
        assert!(compute_rms(&bal_out) > 0.0035, "Balanced must never gate soft whispers");

        let mut strong = VoiceIsolator::new();
        let distant_noise: Vec<f32> = (0..1024)
            .map(|n| 0.004 * (2.0 * PI * 350.0 * n as f32 / SAMPLE_RATE_HZ).sin())
            .collect();
        let mut gated_out = Vec::new();
        strong.process_chunk(VoiceIsolationMode::Strong, &distant_noise, |s| {
            gated_out.extend_from_slice(s);
        });
        assert_eq!(compute_rms(&gated_out), 0.0, "Strong should suppress distant noise before onset");

        let near_speech: Vec<f32> = (0..1024)
            .map(|n| 0.08 * (2.0 * PI * 600.0 * n as f32 / SAMPLE_RATE_HZ).sin())
            .collect();
        let mut speech_out = Vec::new();
        strong.process_chunk(VoiceIsolationMode::Strong, &near_speech, |s| {
            speech_out.extend_from_slice(s);
        });
        // Pre-roll + active frame emitted once onset passes SNR gate.
        assert!(compute_rms(&speech_out[speech_out.len() - 1024..]) > 0.04);
    }
}
