//! Push-to-talk voice chat. Everyone in the match hears everyone, both teams.
//!
//! The microphone is only open while the talk key is held. Audio is 16 kHz mono,
//! IMA ADPCM (4 bits per sample, about 65 kbit/s), one independent 20 ms frame per packet.

use boba_protocol::{VOICE_FRAME_BYTES, VOICE_FRAME_SAMPLES, VOICE_SAMPLE_RATE};
use std::collections::VecDeque;
use std::ffi::{c_int, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub type VoiceFrame = [u8; VOICE_FRAME_BYTES];

/// Audio buffered before a speaker starts playing, absorbs network and frame jitter (80 ms).
const PREBUFFER_SAMPLES: usize = VOICE_FRAME_SAMPLES * 4;
/// Oldest audio is dropped beyond this, so voice never lags far behind (400 ms).
const MAX_BUFFER_SAMPLES: usize = VOICE_FRAME_SAMPLES * 20;
/// Microphone backlog limit in case the game stalls (200 ms).
const MAX_MIC_SAMPLES: usize = VOICE_FRAME_SAMPLES * 10;
/// How long a speaker stays on the HUD after their last packet.
const SPEAKING_HOLD: Duration = Duration::from_millis(350);

// ---------------------------------------------------------------- IMA ADPCM

const STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107,
    118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963,
    1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894,
    6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794,
    32767,
];
const INDEX_SHIFT: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];

#[derive(Clone, Copy, Default)]
struct Adpcm {
    predictor: i32,
    index: i32,
}

impl Adpcm {
    fn decode(&mut self, code: u8) -> i16 {
        let step = STEPS[self.index as usize];
        let mut diff = step >> 3;
        if code & 4 != 0 {
            diff += step;
        }
        if code & 2 != 0 {
            diff += step >> 1;
        }
        if code & 1 != 0 {
            diff += step >> 2;
        }
        if code & 8 != 0 {
            diff = -diff;
        }
        self.predictor = (self.predictor + diff).clamp(i16::MIN as i32, i16::MAX as i32);
        self.index = (self.index + INDEX_SHIFT[(code & 7) as usize]).clamp(0, 88);
        self.predictor as i16
    }

    fn encode(&mut self, sample: i16) -> u8 {
        let step = STEPS[self.index as usize];
        let delta = sample as i32 - self.predictor;
        let sign = if delta < 0 { 8 } else { 0 };
        let code = sign | ((delta.abs() * 4 / step).min(7) as u8);
        self.decode(code);
        code
    }
}

/// Frame layout: predictor (i16 LE), step index (u8), then two samples per byte. Each frame
/// carries its own decoder state, so a lost packet never corrupts the next one.
fn encode_frame(state: &mut Adpcm, pcm: &[i16; VOICE_FRAME_SAMPLES]) -> VoiceFrame {
    let mut out = [0u8; VOICE_FRAME_BYTES];
    out[..2].copy_from_slice(&(state.predictor as i16).to_le_bytes());
    out[2] = state.index as u8;
    for (byte, pair) in out[3..].iter_mut().zip(pcm.chunks_exact(2)) {
        *byte = state.encode(pair[0]) | (state.encode(pair[1]) << 4);
    }
    out
}

fn decode_frame(frame: &VoiceFrame, mut emit: impl FnMut(i16)) {
    let mut state = Adpcm {
        predictor: i16::from_le_bytes([frame[0], frame[1]]) as i32,
        // Network input: clamp before it is used as a table index.
        index: (frame[2] as i32).min(88),
    };
    for &byte in &frame[3..] {
        emit(state.decode(byte & 0x0F));
        emit(state.decode(byte >> 4));
    }
}

// -------------------------------------------------------------------- mixer

struct Speaker {
    net_id: u32,
    pcm: VecDeque<i16>,
    playing: bool,
    last_heard: Instant,
}

#[derive(Default)]
struct Mixer {
    speakers: Vec<Speaker>,
    volume: f32,
}

impl Mixer {
    fn push(&mut self, net_id: u32, frame: &VoiceFrame, now: Instant) {
        let i = self.speakers.iter().position(|s| s.net_id == net_id).unwrap_or_else(|| {
            self.speakers.push(Speaker {
                net_id,
                pcm: VecDeque::with_capacity(MAX_BUFFER_SAMPLES + VOICE_FRAME_SAMPLES),
                playing: false,
                last_heard: now,
            });
            self.speakers.len() - 1
        });
        let s = &mut self.speakers[i];
        s.last_heard = now;
        decode_frame(frame, |v| s.pcm.push_back(v));
        if s.pcm.len() > MAX_BUFFER_SAMPLES {
            let excess = s.pcm.len() - PREBUFFER_SAMPLES;
            s.pcm.drain(..excess);
        }
    }

    fn mix(&mut self, out: &mut [i16], now: Instant) {
        for s in &mut self.speakers {
            // Very short phrases never fill the prebuffer: play them once the sender goes quiet.
            let finished = now.duration_since(s.last_heard) > Duration::from_millis(120);
            if !s.playing && (s.pcm.len() >= PREBUFFER_SAMPLES || (finished && !s.pcm.is_empty())) {
                s.playing = true;
            }
        }
        for o in out {
            let mut sum = 0i32;
            for s in self.speakers.iter_mut().filter(|s| s.playing) {
                match s.pcm.pop_front() {
                    Some(v) => sum += v as i32,
                    None => s.playing = false,
                }
            }
            *o = (sum as f32 * self.volume).clamp(i16::MIN as f32, i16::MAX as f32) as i16;
        }
    }
}

// ------------------------------------------------------------ audio devices

unsafe extern "C" {
    fn boba_audio_open(
        capture: c_int,
        sample_rate: u32,
        cb: extern "C" fn(*mut c_void, *mut i16, *const i16, u32),
        user: *mut c_void,
    ) -> *mut c_void;
    fn boba_audio_start(device: *mut c_void) -> c_int;
    fn boba_audio_stop(device: *mut c_void);
    fn boba_audio_close(device: *mut c_void);
}

#[derive(Default)]
struct Shared {
    mic: Mutex<VecDeque<i16>>,
    mixer: Mutex<Mixer>,
    mic_failed: AtomicBool,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

extern "C" fn on_capture(user: *mut c_void, _out: *mut i16, input: *const i16, frames: u32) {
    if input.is_null() {
        return;
    }
    // Safety: `user` is the `Shared` kept alive by `Device`, `input` holds `frames` mono samples.
    let (shared, pcm) = unsafe { (&*(user as *const Shared), std::slice::from_raw_parts(input, frames as usize)) };
    let mut mic = lock(&shared.mic);
    mic.extend(pcm);
    let excess = mic.len().saturating_sub(MAX_MIC_SAMPLES);
    mic.drain(..excess);
}

extern "C" fn on_playback(user: *mut c_void, out: *mut i16, _input: *const i16, frames: u32) {
    if out.is_null() {
        return;
    }
    // Safety: `user` is the `Shared` kept alive by `Device`, `out` holds `frames` mono samples.
    let (shared, pcm) = unsafe { (&*(user as *const Shared), std::slice::from_raw_parts_mut(out, frames as usize)) };
    lock(&shared.mixer).mix(pcm, Instant::now());
}

struct Device {
    raw: *mut c_void,
    /// Keeps the callback's user pointer valid until the device is closed.
    _shared: Arc<Shared>,
}

impl Device {
    fn open(capture: bool, shared: &Arc<Shared>) -> Option<Self> {
        let cb = if capture { on_capture } else { on_playback };
        let user = Arc::as_ptr(shared) as *mut c_void;
        let raw = unsafe { boba_audio_open(capture as c_int, VOICE_SAMPLE_RATE, cb, user) };
        (!raw.is_null()).then(|| Self { raw, _shared: shared.clone() })
    }

    fn start(&self) -> bool {
        unsafe { boba_audio_start(self.raw) != 0 }
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            boba_audio_stop(self.raw);
            boba_audio_close(self.raw);
        }
    }
}

enum Cmd {
    Talk(bool),
    StartPlayback,
}

/// Opening and starting devices can block for tens of milliseconds, so it never
/// happens on the render thread. Exits when the `Sender` is dropped.
fn run_devices(rx: Receiver<Cmd>, shared: Arc<Shared>) {
    let mut mic: Option<Device> = None;
    let mut speaker: Option<Device> = None;
    while let Ok(cmd) = rx.recv() {
        match cmd {
            Cmd::Talk(true) => {
                lock(&shared.mic).clear();
                mic = Device::open(true, &shared).filter(Device::start);
                shared.mic_failed.store(mic.is_none(), Ordering::Relaxed);
            }
            // Closing (not just pausing) releases the microphone at OS level.
            Cmd::Talk(false) => mic = None,
            Cmd::StartPlayback => {
                if speaker.is_none() {
                    speaker = Device::open(false, &shared).filter(Device::start);
                }
            }
        }
    }
    drop(mic);
    drop(speaker);
}

// --------------------------------------------------------------- public API

pub struct VoiceChat {
    shared: Arc<Shared>,
    tx: Option<Sender<Cmd>>,
    worker: Option<JoinHandle<()>>,
    talking: bool,
    playback_requested: bool,
    encoder: Adpcm,
}

impl VoiceChat {
    pub fn new() -> Self {
        let shared = Arc::new(Shared::default());
        let (tx, rx) = channel();
        let worker_shared = shared.clone();
        let worker = std::thread::Builder::new()
            .name("boba-voice".to_string())
            .spawn(move || run_devices(rx, worker_shared))
            .ok();
        Self { shared, tx: Some(tx), worker, talking: false, playback_requested: false, encoder: Adpcm::default() }
    }

    fn send(&self, cmd: Cmd) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(cmd);
        }
    }

    /// Opens the microphone on key press and closes it on release.
    pub fn set_talking(&mut self, talking: bool) {
        if self.talking != talking {
            self.talking = talking;
            self.encoder = Adpcm::default();
            self.shared.mic_failed.store(false, Ordering::Relaxed);
            self.send(Cmd::Talk(talking));
        }
    }

    pub fn talking(&self) -> bool {
        self.talking
    }

    pub fn mic_failed(&self) -> bool {
        self.shared.mic_failed.load(Ordering::Relaxed)
    }

    pub fn set_volume_pct(&mut self, pct: u16) {
        lock(&self.shared.mixer).volume = pct as f32 / 100.0;
    }

    /// Next captured frame ready to send, while talking.
    pub fn next_frame(&mut self) -> Option<VoiceFrame> {
        if !self.talking {
            return None;
        }
        let mut pcm = [0i16; VOICE_FRAME_SAMPLES];
        {
            let mut mic = lock(&self.shared.mic);
            if mic.len() < VOICE_FRAME_SAMPLES {
                return None;
            }
            for (dst, src) in pcm.iter_mut().zip(mic.drain(..VOICE_FRAME_SAMPLES)) {
                *dst = src;
            }
        }
        Some(encode_frame(&mut self.encoder, &pcm))
    }

    pub fn receive(&mut self, net_id: u32, frame: &VoiceFrame) {
        if !self.playback_requested {
            self.playback_requested = true;
            self.send(Cmd::StartPlayback);
        }
        lock(&self.shared.mixer).push(net_id, frame, Instant::now());
    }

    /// Calls `f` with the net id of everyone heard in the last moments.
    pub fn for_each_speaking(&self, mut f: impl FnMut(u32)) {
        let now = Instant::now();
        for s in &lock(&self.shared.mixer).speakers {
            if now.duration_since(s.last_heard) < SPEAKING_HOLD {
                f(s.net_id);
            }
        }
    }
}

impl Drop for VoiceChat {
    fn drop(&mut self) {
        self.tx = None;
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(offset: usize) -> [i16; VOICE_FRAME_SAMPLES] {
        std::array::from_fn(|i| {
            let t = (offset + i) as f32 / VOICE_SAMPLE_RATE as f32;
            ((t * 440.0 * std::f32::consts::TAU).sin() * 9000.0) as i16
        })
    }

    #[test]
    fn codec_round_trip_is_close_and_survives_packet_loss() {
        let mut enc = Adpcm::default();
        let (mut signal, mut noise) = (0f64, 0f64);
        for n in 0..50 {
            let pcm = tone(n * VOICE_FRAME_SAMPLES);
            let frame = encode_frame(&mut enc, &pcm);
            // Lose every third packet, and skip the first one while the step size adapts.
            if n == 0 || n % 3 == 0 {
                continue;
            }
            let mut out = Vec::new();
            decode_frame(&frame, |v| out.push(v));
            assert_eq!(out.len(), VOICE_FRAME_SAMPLES);
            for (a, b) in pcm.iter().zip(&out) {
                signal += (*a as f64).powi(2);
                noise += (*a as f64 - *b as f64).powi(2);
            }
        }
        let snr_db = 10.0 * (signal / noise).log10();
        assert!(snr_db > 20.0, "codec SNR too low: {snr_db:.1} dB");
    }

    #[test]
    fn garbage_frames_never_panic() {
        for b in 0..=255u8 {
            decode_frame(&[b; VOICE_FRAME_BYTES], |_| {});
        }
    }

    #[test]
    fn mixer_prebuffers_mixes_speakers_and_bounds_latency() {
        let now = Instant::now();
        let mut m = Mixer { volume: 1.0, ..Default::default() };
        let mut enc = Adpcm::default();
        let frames: Vec<VoiceFrame> = (0..60).map(|n| encode_frame(&mut enc, &tone(n * VOICE_FRAME_SAMPLES))).collect();
        let mut out = [0i16; VOICE_FRAME_SAMPLES];

        m.push(1, &frames[0], now);
        m.mix(&mut out, now);
        assert!(out.iter().all(|&v| v == 0), "must wait for the prebuffer");

        for f in &frames[1..4] {
            m.push(1, f, now);
            m.push(2, f, now);
        }
        m.mix(&mut out, now);
        assert!(out.iter().any(|&v| v != 0));

        // A short phrase still plays once its sender goes quiet.
        let later = now + Duration::from_millis(200);
        m.mix(&mut out, later);
        assert!(m.speakers[1].playing);

        for f in &frames {
            m.push(1, f, now);
        }
        assert!(m.speakers[0].pcm.len() <= MAX_BUFFER_SAMPLES);

        m.volume = 0.0;
        m.mix(&mut out, now);
        assert!(out.iter().all(|&v| v == 0));
    }
}
