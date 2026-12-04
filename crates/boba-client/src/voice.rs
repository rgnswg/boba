//! Push-to-talk voice chat. Everyone in the match hears everyone, both teams.
//!
//! The microphone is only open while the talk key is held. Audio is 16 kHz mono,
//! IMA ADPCM (4 bits per sample, about 65 kbit/s), one independent 20 ms frame per packet.

use boba_protocol::{VOICE_FRAME_BYTES, VOICE_FRAME_SAMPLES, VOICE_SAMPLE_RATE};
use std::collections::VecDeque;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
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

// --------------------------------------------------------------- microphone

/// Loudness speech is leveled to (RMS of a 16-bit sample).
const TARGET_RMS: f32 = 4000.0;
/// Many microphones pop when they open; that part is silenced.
const MIC_SETTLE_SAMPLES: usize = VOICE_SAMPLE_RATE as usize / 8;
/// Below this raw loudness the microphone is considered dead or muted.
const DEAD_MIC_RMS: f32 = 25.0;

/// Cleans and levels the microphone: removes DC offset and rumble, then brings quiet and loud
/// microphones to a similar loudness without amplifying background noise between words.
struct Mic {
    out: VecDeque<i16>,
    block: Vec<f32>,
    hp: [(f32, f32); 2],
    since_open: usize,
    noise_floor: f32,
    agc: f32,
    user_gain: f32,
    /// Output loudness of the last block, 0..1, for level meters.
    level: f32,
    /// Loudest raw block since the microphone opened.
    loudest_raw: f32,
}

impl Default for Mic {
    fn default() -> Self {
        Self {
            out: VecDeque::with_capacity(MAX_MIC_SAMPLES + VOICE_FRAME_SAMPLES),
            block: Vec::with_capacity(VOICE_FRAME_SAMPLES),
            hp: [(0.0, 0.0); 2],
            since_open: 0,
            noise_floor: 100.0,
            agc: 1.0,
            user_gain: 1.0,
            level: 0.0,
            loudest_raw: 0.0,
        }
    }
}

impl Mic {
    /// Called when the microphone opens. The learned gain is kept between key presses.
    fn reopen(&mut self) {
        self.out.clear();
        self.block.clear();
        self.hp = [(0.0, 0.0); 2];
        self.since_open = 0;
        self.level = 0.0;
        self.loudest_raw = 0.0;
    }

    fn process(&mut self, pcm: &[i16]) {
        // One-pole high-pass at about 110 Hz, applied twice.
        const K: f32 = 0.958;
        for &s in pcm {
            let mut x = s as f32;
            if self.since_open == 0 {
                self.hp[0].0 = x;
            }
            for (prev_in, prev_out) in &mut self.hp {
                let y = K * (*prev_out + x - *prev_in);
                *prev_in = x;
                *prev_out = y;
                x = y;
            }
            self.since_open += 1;
            self.block.push(if self.since_open > MIC_SETTLE_SAMPLES { x } else { 0.0 });
            if self.block.len() == VOICE_FRAME_SAMPLES {
                self.finish_block();
            }
        }
        let excess = self.out.len().saturating_sub(MAX_MIC_SAMPLES);
        self.out.drain(..excess);
    }

    fn finish_block(&mut self) {
        let rms = rms(self.block.iter().copied());
        if self.since_open > MIC_SETTLE_SAMPLES + VOICE_FRAME_SAMPLES {
            self.loudest_raw = self.loudest_raw.max(rms);
            self.noise_floor = (self.noise_floor * 1.005).min(rms).max(5.0);
            if rms > (self.noise_floor * 3.0).max(60.0) {
                let wanted = (TARGET_RMS / rms).clamp(0.25, 16.0);
                self.agc += (wanted - self.agc) * if wanted < self.agc { 0.3 } else { 0.06 };
            }
        }
        let gain = self.agc * self.user_gain;
        self.level = (rms * gain / 8000.0).min(1.0);
        for x in self.block.drain(..) {
            // Soft limiter: loud peaks are rounded off, not clipped.
            self.out.push_back(((x * gain / 30000.0).tanh() * 30000.0) as i16);
        }
    }
}

fn rms(samples: impl ExactSizeIterator<Item = f32>) -> f32 {
    let n = samples.len().max(1) as f32;
    (samples.map(|x| x * x).sum::<f32>() / n).sqrt()
}

// -------------------------------------------------------------------- mixer

struct Speaker {
    net_id: u32,
    pcm: VecDeque<i16>,
    playing: bool,
    last_heard: Instant,
    /// Loudness of the last received frame, 0..1.
    level: f32,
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
                level: 0.0,
            });
            self.speakers.len() - 1
        });
        let s = &mut self.speakers[i];
        s.last_heard = now;
        let mut energy = 0f32;
        decode_frame(frame, |v| {
            energy += (v as f32).powi(2);
            s.pcm.push_back(v);
        });
        s.level = ((energy / VOICE_FRAME_SAMPLES as f32).sqrt() / 8000.0).min(1.0);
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
        name: *const c_char,
        sample_rate: u32,
        cb: extern "C" fn(*mut c_void, *mut i16, *const i16, u32),
        user: *mut c_void,
    ) -> *mut c_void;
    fn boba_audio_list(capture: c_int, names: *mut [c_char; 256], max: c_int) -> c_int;
    fn boba_audio_start(device: *mut c_void) -> c_int;
    fn boba_audio_stop(device: *mut c_void);
    fn boba_audio_close(device: *mut c_void);
}

/// Names of the available devices, filled in by the worker thread.
#[derive(Default, Clone)]
pub struct DeviceLists {
    pub mics: Vec<String>,
    pub speakers: Vec<String>,
}

#[derive(Default)]
struct Shared {
    mic: Mutex<Mic>,
    mixer: Mutex<Mixer>,
    devices: Mutex<DeviceLists>,
    mic_failed: AtomicBool,
    speaker_failed: AtomicBool,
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
    lock(&shared.mic).process(pcm);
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
    /// An empty or unknown `name` opens the system default.
    fn open(capture: bool, name: &str, shared: &Arc<Shared>) -> Option<Self> {
        let cb = if capture { on_capture } else { on_playback };
        let user = Arc::as_ptr(shared) as *mut c_void;
        let name = CString::new(name).ok().filter(|n| !n.is_empty());
        let name_ptr = name.as_ref().map_or(std::ptr::null(), |n| n.as_ptr());
        let raw = unsafe { boba_audio_open(capture as c_int, name_ptr, VOICE_SAMPLE_RATE, cb, user) };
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

fn list_devices(capture: bool) -> Vec<String> {
    const MAX: usize = 32;
    let mut names = [[0 as c_char; 256]; MAX];
    let n = unsafe { boba_audio_list(capture as c_int, names.as_mut_ptr(), MAX as c_int) };
    names[..n.clamp(0, MAX as c_int) as usize]
        .iter()
        // Safety: the shim always NUL-terminates each name.
        .map(|n| unsafe { CStr::from_ptr(n.as_ptr()) }.to_string_lossy().into_owned())
        // PulseAudio lists speaker monitors as microphones; they would send the game's own sound.
        .filter(|n| !n.is_empty() && !(capture && n.starts_with("Monitor of ")))
        .collect()
}

enum Cmd {
    Talk(bool),
    StartPlayback,
    ListDevices,
    SelectDevices { mic: String, speaker: String },
}

/// Opening and starting devices can block for tens of milliseconds, so it never
/// happens on the render thread. Exits when the `Sender` is dropped.
fn run_devices(rx: Receiver<Cmd>, shared: Arc<Shared>) {
    let (mut mic_name, mut speaker_name) = (String::new(), String::new());
    let mut mic: Option<Device> = None;
    let mut speaker: Option<Device> = None;
    let open_mic = |name: &str| {
        lock(&shared.mic).reopen();
        let d = Device::open(true, name, &shared).filter(Device::start);
        shared.mic_failed.store(d.is_none(), Ordering::Relaxed);
        d
    };
    let open_speaker = |name: &str| {
        let d = Device::open(false, name, &shared).filter(Device::start);
        shared.speaker_failed.store(d.is_none(), Ordering::Relaxed);
        d
    };
    while let Ok(cmd) = rx.recv() {
        match cmd {
            Cmd::Talk(true) => {
                drop(mic.take());
                mic = open_mic(&mic_name);
            }
            // Closing (not just pausing) releases the microphone at OS level.
            Cmd::Talk(false) => mic = None,
            Cmd::StartPlayback => {
                if speaker.is_none() {
                    speaker = open_speaker(&speaker_name);
                }
            }
            Cmd::ListDevices => {
                let lists = DeviceLists { mics: list_devices(true), speakers: list_devices(false) };
                *lock(&shared.devices) = lists;
            }
            Cmd::SelectDevices { mic: m, speaker: sp } => {
                if m != mic_name {
                    mic_name = m;
                    if mic.take().is_some() {
                        mic = open_mic(&mic_name);
                    }
                }
                if sp != speaker_name {
                    speaker_name = sp;
                    if speaker.take().is_some() || shared.speaker_failed.load(Ordering::Relaxed) {
                        speaker = open_speaker(&speaker_name);
                    }
                }
            }
        }
    }
    drop(mic);
    drop(speaker);
}

// --------------------------------------------------------------- public API

/// Speaker id used for local test sounds (never a real unit).
const TEST_ID: u32 = u32::MAX;
const TEST_SECS: f32 = 3.0;

/// Device test: record the microphone, then play it back. Never both at once, so
/// laptop speakers cannot feed back into the microphone.
enum AudioTest {
    Idle,
    Recording { start: Instant, frames: Vec<VoiceFrame> },
    Playing { start: Instant, sent: usize, frames: Vec<VoiceFrame> },
}

#[derive(Clone, Copy, PartialEq)]
pub enum TestStatus {
    Idle,
    /// Seconds left to speak.
    Recording(f32),
    Playing,
}

pub struct VoiceChat {
    shared: Arc<Shared>,
    tx: Option<Sender<Cmd>>,
    worker: Option<JoinHandle<()>>,
    talking: bool,
    playback_requested: bool,
    encoder: Adpcm,
    selected: (String, String),
    test: AudioTest,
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
        Self {
            shared,
            tx: Some(tx),
            worker,
            talking: false,
            playback_requested: false,
            encoder: Adpcm::default(),
            selected: Default::default(),
            test: AudioTest::Idle,
        }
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

    pub fn speaker_failed(&self) -> bool {
        self.shared.speaker_failed.load(Ordering::Relaxed)
    }

    /// Microphone loudness as others hear it, 0..1.
    pub fn mic_level(&self) -> f32 {
        if self.talking { lock(&self.shared.mic).level } else { 0.0 }
    }

    /// The microphone has been open for a while and only delivers silence.
    pub fn mic_silent(&self) -> bool {
        let mic = lock(&self.shared.mic);
        self.talking && mic.since_open > VOICE_SAMPLE_RATE as usize * 3 / 2 && mic.loudest_raw < DEAD_MIC_RMS
    }

    /// Applies volumes and device choices; cheap enough to call every frame.
    pub fn configure(&mut self, mic: &str, speaker: &str, mic_volume_pct: u16, volume_pct: u16) {
        lock(&self.shared.mic).user_gain = mic_volume_pct as f32 / 100.0;
        lock(&self.shared.mixer).volume = volume_pct as f32 / 100.0;
        if self.selected.0 != mic || self.selected.1 != speaker {
            self.selected = (mic.to_string(), speaker.to_string());
            self.send(Cmd::SelectDevices { mic: mic.to_string(), speaker: speaker.to_string() });
        }
    }

    pub fn refresh_devices(&self) {
        self.send(Cmd::ListDevices);
    }

    pub fn devices(&self) -> DeviceLists {
        lock(&self.shared.devices).clone()
    }

    pub fn start_mic_test(&mut self) {
        self.set_talking(true);
        self.test = AudioTest::Recording { start: Instant::now(), frames: Vec::with_capacity(160) };
    }

    pub fn start_speaker_test(&mut self) {
        self.stop_test();
        let mut enc = Adpcm::default();
        let frames = (0..40)
            .map(|n| {
                let pcm = std::array::from_fn(|i| {
                    let t = (n * VOICE_FRAME_SAMPLES + i) as f32 / VOICE_SAMPLE_RATE as f32;
                    let hz = if n < 20 { 523.0 } else { 784.0 };
                    ((t * hz * std::f32::consts::TAU).sin() * 6000.0) as i16
                });
                encode_frame(&mut enc, &pcm)
            })
            .collect();
        self.test = AudioTest::Playing { start: Instant::now(), sent: 0, frames };
    }

    pub fn stop_test(&mut self) {
        if matches!(self.test, AudioTest::Recording { .. }) {
            self.set_talking(false);
        }
        self.test = AudioTest::Idle;
    }

    pub fn test_status(&self) -> TestStatus {
        match &self.test {
            AudioTest::Idle => TestStatus::Idle,
            AudioTest::Recording { start, .. } => {
                TestStatus::Recording((TEST_SECS - start.elapsed().as_secs_f32()).max(0.0))
            }
            AudioTest::Playing { .. } => TestStatus::Playing,
        }
    }

    /// Advances a running device test; call once per frame.
    pub fn update_test(&mut self) {
        match std::mem::replace(&mut self.test, AudioTest::Idle) {
            AudioTest::Idle => {}
            AudioTest::Recording { start, mut frames } => {
                while let Some(f) = self.next_frame() {
                    frames.push(f);
                }
                self.test = if start.elapsed().as_secs_f32() < TEST_SECS {
                    AudioTest::Recording { start, frames }
                } else {
                    self.set_talking(false);
                    AudioTest::Playing { start: Instant::now(), sent: 0, frames }
                };
            }
            AudioTest::Playing { start, mut sent, frames } => {
                let due = (start.elapsed().as_millis() / 20) as usize + 1;
                while sent < due.min(frames.len()) {
                    self.receive(TEST_ID, &frames[sent]);
                    sent += 1;
                }
                // Stay in this state until the buffered tail has been heard.
                if due < frames.len() + 10 {
                    self.test = AudioTest::Playing { start, sent, frames };
                }
            }
        }
    }

    /// Next captured frame ready to send, while talking.
    pub fn next_frame(&mut self) -> Option<VoiceFrame> {
        if !self.talking {
            return None;
        }
        let mut pcm = [0i16; VOICE_FRAME_SAMPLES];
        {
            let mut mic = lock(&self.shared.mic);
            if mic.out.len() < VOICE_FRAME_SAMPLES {
                return None;
            }
            for (dst, src) in pcm.iter_mut().zip(mic.out.drain(..VOICE_FRAME_SAMPLES)) {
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

    /// Calls `f` with the net id and loudness (0..1) of everyone heard in the last moments.
    pub fn for_each_speaking(&self, mut f: impl FnMut(u32, f32)) {
        let now = Instant::now();
        for s in &lock(&self.shared.mixer).speakers {
            if now.duration_since(s.last_heard) < SPEAKING_HOLD {
                f(s.net_id, s.level);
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

    /// Feeds `secs` of a 300 Hz tone with the given amplitude and DC offset, returns the output.
    fn run_mic(mic: &mut Mic, amplitude: f32, offset: f32, secs: f32) -> Vec<f32> {
        let mut out = Vec::new();
        for n in 0..(secs * 50.0) as usize {
            let pcm: Vec<i16> = (0..VOICE_FRAME_SAMPLES)
                .map(|i| {
                    let t = (n * VOICE_FRAME_SAMPLES + i) as f32 / VOICE_SAMPLE_RATE as f32;
                    // Syllables: 200 ms on, 100 ms off, so the noise floor can be learned.
                    let on = if t % 0.3 < 0.2 { 1.0 } else { 0.02 };
                    (offset + (t * 300.0 * std::f32::consts::TAU).sin() * amplitude * on) as i16
                })
                .collect();
            mic.process(&pcm);
            out.extend(mic.out.drain(..).map(|v| v as f32));
        }
        out
    }

    #[test]
    fn mic_removes_offset_and_levels_quiet_and_loud_voices() {
        for (amplitude, offset) in [(500.0, -9000.0), (500.0, 0.0), (20000.0, 0.0)] {
            let mut mic = Mic::default();
            let out = run_mic(&mut mic, amplitude, offset, 6.0);
            let tail = &out[out.len() - VOICE_SAMPLE_RATE as usize * 3 / 2..];
            let mean = tail.iter().sum::<f32>() / tail.len() as f32;
            let loud = rms(tail.iter().copied());
            assert!(mean.abs() < 60.0, "offset left: {mean}");
            assert!((1800.0..5500.0).contains(&loud), "amplitude {amplitude}: rms {loud}");
        }
    }

    #[test]
    fn mic_does_not_amplify_steady_noise_and_reports_dead_input() {
        let mut mic = Mic::default();
        let mut seed = 1u32;
        for _ in 0..300 {
            let pcm: Vec<i16> = (0..VOICE_FRAME_SAMPLES)
                .map(|_| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    ((seed >> 16) as i16) / 100
                })
                .collect();
            mic.process(&pcm);
        }
        assert!(mic.agc < 2.0, "noise was amplified by {}", mic.agc);
        assert!(mic.loudest_raw > DEAD_MIC_RMS);

        mic.reopen();
        for _ in 0..100 {
            mic.process(&[0; VOICE_FRAME_SAMPLES]);
        }
        assert!(mic.loudest_raw < DEAD_MIC_RMS);
    }
}
