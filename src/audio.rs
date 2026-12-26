use std::collections::HashMap;
use std::fs::File;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use rodio::{OutputStream, Sink, Source};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{Decoder as SymDecoder, DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::{FormatOptions, FormatReader};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoPan {
    Left,
    Center,
    Right,
}

impl StereoPan {
    pub fn from_str(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "left" => StereoPan::Left,
            "right" => StereoPan::Right,
            _ => StereoPan::Center,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClickTone {
    Neutral,
    Correct,
    Incorrect,
}

enum AudioCmd {
    PlaySfx {
        path: PathBuf,
        volume: f32,
        pan: StereoPan,
    },
    PlayClick {
        tone: ClickTone,
        volume: f32,
    },
    PlayMusic {
        path: PathBuf,
        volume: f32,
    },
    Preload(Vec<PathBuf>),
    StopMusic,
    SetMusicVolume(f32),
}

#[derive(Clone)]
pub struct AudioEngine {
    tx: Option<Sender<AudioCmd>>,
}

struct CachedSample {
    samples: Arc<Vec<f32>>,
    channels: u16,
    sample_rate: u32,
}

/// Direct `symphonia` streaming source backed by `std::fs::File` (which supplies exact `byte_len()`
/// and seeking, avoiding `rodio 0.20`'s `ReadSeekSource` panic on `.m4a` / ISOMP4 files).
struct SymphoniaSource {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn SymDecoder>,
    track_id: u32,
    channels: u16,
    sample_rate: u32,
    samples: Vec<f32>,
    offset: usize,
}

impl SymphoniaSource {
    fn open(path: &Path) -> Option<Self> {
        let file = File::open(path).ok()?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }
        let format_opts = FormatOptions {
            enable_gapless: true,
            ..Default::default()
        };
        let probed = symphonia::default::get_probe()
            .format(&hint, mss, &format_opts, &MetadataOptions::default())
            .ok()?;
        let mut format = probed.format;

        let track = format
            .default_track()
            .filter(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .or_else(|| {
                format
                    .tracks()
                    .iter()
                    .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            })?;
        let track_id = track.id;
        let mut decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())
            .ok()?;

        // Decode first valid audio packet to determine exact channels & sample rate
        let mut retries = 0usize;
        let (channels, sample_rate, first_samples) = loop {
            let packet = format.next_packet().ok()?;
            if packet.track_id() != track_id {
                continue;
            }
            match decoder.decode(&packet) {
                Ok(decoded) => {
                    let spec = *decoded.spec();
                    let ch = spec.channels.count().max(1) as u16;
                    let sr = spec.rate.max(8000);
                    let mut buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
                    buf.copy_interleaved_ref(decoded);
                    if !buf.samples().is_empty() {
                        break (ch, sr, buf.samples().to_vec());
                    }
                }
                Err(SymError::DecodeError(_)) => {
                    retries += 1;
                    if retries > 4 {
                        return None;
                    }
                }
                Err(_) => return None,
            }
        };

        Some(Self {
            format,
            decoder,
            track_id,
            channels,
            sample_rate,
            samples: first_samples,
            offset: 0,
        })
    }

    fn refill(&mut self) -> bool {
        let mut retries = 0usize;
        loop {
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(_) => return false,
            };
            if packet.track_id() != self.track_id {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    let spec = *decoded.spec();
                    let mut buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
                    buf.copy_interleaved_ref(decoded);
                    if !buf.samples().is_empty() {
                        self.samples.clear();
                        self.samples.extend_from_slice(buf.samples());
                        self.offset = 0;
                        return true;
                    }
                }
                Err(SymError::DecodeError(_)) => {
                    retries += 1;
                    if retries > 4 {
                        return false;
                    }
                }
                Err(_) => return false,
            }
        }
    }
}

impl Iterator for SymphoniaSource {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        if self.offset >= self.samples.len() && !self.refill() {
            return None;
        }
        let s = self.samples[self.offset];
        self.offset += 1;
        Some(s)
    }
}

impl Source for SymphoniaSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> u16 {
        self.channels
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

struct PannedSource {
    samples: Arc<Vec<f32>>,
    in_channels: usize,
    sample_rate: u32,
    frame_idx: usize,
    out_channel: usize, // 0 = left, 1 = right
    gain_l: f32,
    gain_r: f32,
}

impl PannedSource {
    fn new(cached: &CachedSample, volume: f32, pan: StereoPan) -> Self {
        let vol = volume.clamp(0.0, 1.5);
        let (gain_l, gain_r) = match pan {
            StereoPan::Left => (vol, 0.0),
            StereoPan::Right => (0.0, vol),
            StereoPan::Center => (vol, vol),
        };
        Self {
            samples: Arc::clone(&cached.samples),
            in_channels: cached.channels.max(1) as usize,
            sample_rate: cached.sample_rate.max(8000),
            frame_idx: 0,
            out_channel: 0,
            gain_l,
            gain_r,
        }
    }
}

impl Iterator for PannedSource {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        let base = self.frame_idx * self.in_channels;
        if base >= self.samples.len() {
            return None;
        }
        let mono_or_ch = if self.in_channels == 1 {
            self.samples[base]
        } else {
            let l = self.samples[base];
            let r = *self.samples.get(base + 1).unwrap_or(&l);
            // Mix to mono when hard-panning so stereo sources don't lose one side
            if (self.gain_l == 0.0) != (self.gain_r == 0.0) {
                (l + r) * 0.5
            } else if self.out_channel == 0 {
                l
            } else {
                r
            }
        };

        let sample = if self.out_channel == 0 {
            self.out_channel = 1;
            mono_or_ch * self.gain_l
        } else {
            self.out_channel = 0;
            self.frame_idx += 1;
            mono_or_ch * self.gain_r
        };
        Some(sample)
    }
}

impl Source for PannedSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> u16 {
        2
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn total_duration(&self) -> Option<Duration> {
        let frames = self.samples.len() / self.in_channels.max(1);
        Some(Duration::from_secs_f64(
            frames as f64 / self.sample_rate as f64,
        ))
    }
}

fn decode_sample(path: &Path) -> Option<CachedSample> {
    let src = SymphoniaSource::open(path)?;
    let channels = src.channels();
    let sample_rate = src.sample_rate();
    let samples: Vec<f32> = src.collect();
    if samples.is_empty() {
        return None;
    }
    Some(CachedSample {
        samples: Arc::new(samples),
        channels,
        sample_rate,
    })
}

/// Synthesize a crisp 14 ms mechanical-switch click: exponentially decaying white noise
/// shaped by a 2nd-order RBJ bandpass biquad filter (2400 Hz, Q = 0.8). Pitchless so it
/// never clashes with spoken letters or tone stimuli.
fn synthesize_click(_tone: ClickTone) -> CachedSample {
    let sr: f32 = 44_100.0;
    let n = (0.014 * sr).round() as usize;

    // RBJ Audio EQ Cookbook bandpass (constant skirt gain, peak gain = Q -> normalized by Q)
    let f0: f32 = 2400.0;
    let q: f32 = 0.8;
    let w0 = 2.0 * std::f32::consts::PI * f0 / sr;
    let cos_w0 = w0.cos();
    let alpha = w0.sin() / (2.0 * q);
    let b0 = alpha;
    let b1 = 0.0_f32;
    let b2 = -alpha;
    let a0 = 1.0 + alpha;
    let a1 = -2.0 * cos_w0;
    let a2 = 1.0 - alpha;

    let (b0, b1, b2, a1, a2) = (b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0);

    // Deterministic xorshift32 noise for consistent, zero-dependency click character
    let mut state: u32 = 0x9E37_79B9;
    let mut x1 = 0.0_f32;
    let mut x2 = 0.0_f32;
    let mut y1 = 0.0_f32;
    let mut y2 = 0.0_f32;

    let mut samples = Vec::with_capacity(n);
    for i in 0..n {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let rnd = (state as f32 / u32::MAX as f32) * 2.0 - 1.0;
        let u = i as f32 / n as f32;
        let x0 = rnd * (-6.0 * u).exp();
        let y0 = b0 * x0 + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
        x2 = x1;
        x1 = x0;
        y2 = y1;
        y1 = y0;
        samples.push((y0 * 0.22).clamp(-1.0, 1.0));
    }
    CachedSample {
        samples: Arc::new(samples),
        channels: 1,
        sample_rate: sr as u32,
    }
}

impl AudioEngine {
    pub fn new(enabled: bool) -> Self {
        if !enabled {
            return Self { tx: None };
        }
        let (tx, rx) = mpsc::channel::<AudioCmd>();
        let _ = thread::Builder::new()
            .name("bw-audio".into())
            .spawn(move || {
                let mut output = OutputStream::try_default().ok();
                let mut cache: HashMap<PathBuf, CachedSample> = HashMap::new();
                let mut clicks: HashMap<ClickTone, CachedSample> = HashMap::new();
                let mut music_sink: Option<Sink> = None;

                while let Ok(cmd) = rx.recv() {
                    // Never allow a malformed file or decoder quirk to kill the audio worker thread!
                    let _ = catch_unwind(AssertUnwindSafe(|| match cmd {
                        AudioCmd::Preload(paths) => {
                            for p in paths {
                                if !cache.contains_key(&p) {
                                    if let Some(decoded) = decode_sample(&p) {
                                        cache.insert(p, decoded);
                                    }
                                }
                            }
                        }
                        AudioCmd::PlaySfx { path, volume, pan } => {
                            if volume <= 0.001 {
                                return;
                            }
                            if output.is_none() {
                                output = OutputStream::try_default().ok();
                            }
                            if !cache.contains_key(&path) {
                                if let Some(decoded) = decode_sample(&path) {
                                    cache.insert(path.clone(), decoded);
                                }
                            }
                            if let (Some((_, ref stream_handle)), Some(cached)) =
                                (&output, cache.get(&path))
                            {
                                let src = PannedSource::new(cached, volume, pan);
                                if stream_handle.play_raw(src).is_err() {
                                    // Retry once with a fresh audio output stream (e.g. device changed)
                                    output = OutputStream::try_default().ok();
                                    if let Some((_, ref fresh)) = output {
                                        let retry_src = PannedSource::new(cached, volume, pan);
                                        let _ = fresh.play_raw(retry_src);
                                    }
                                }
                            }
                        }
                        AudioCmd::PlayClick { tone, volume } => {
                            if volume <= 0.001 {
                                return;
                            }
                            if output.is_none() {
                                output = OutputStream::try_default().ok();
                            }
                            let cached = clicks.entry(tone).or_insert_with(|| synthesize_click(tone));
                            if let Some((_, ref stream_handle)) = output {
                                let src = PannedSource::new(cached, volume, StereoPan::Center);
                                if stream_handle.play_raw(src).is_err() {
                                    output = OutputStream::try_default().ok();
                                    if let Some((_, ref fresh)) = output {
                                        let retry_src = PannedSource::new(cached, volume, StereoPan::Center);
                                        let _ = fresh.play_raw(retry_src);
                                    }
                                }
                            }
                        }
                        AudioCmd::PlayMusic { path, volume } => {
                            if let Some(old) = music_sink.take() {
                                old.stop();
                            }
                            if volume <= 0.001 {
                                return;
                            }
                            if output.is_none() {
                                output = OutputStream::try_default().ok();
                            }
                            let Some(source) = SymphoniaSource::open(&path) else {
                                return;
                            };
                            let mut opened_sink = output
                                .as_ref()
                                .and_then(|(_, h)| Sink::try_new(h).ok());
                            if opened_sink.is_none() {
                                output = OutputStream::try_default().ok();
                                opened_sink = output
                                    .as_ref()
                                    .and_then(|(_, h)| Sink::try_new(h).ok());
                            }
                            if let Some(sink) = opened_sink {
                                sink.set_volume(volume.clamp(0.0, 1.5));
                                sink.append(source);
                                music_sink = Some(sink);
                            }
                        }
                        AudioCmd::StopMusic => {
                            if let Some(old) = music_sink.take() {
                                old.stop();
                            }
                        }
                        AudioCmd::SetMusicVolume(v) => {
                            if let Some(sink) = &music_sink {
                                sink.set_volume(v.clamp(0.0, 1.5));
                            }
                        }
                    }));
                }
            });
        Self { tx: Some(tx) }
    }

    pub fn preload(&self, paths: Vec<PathBuf>) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(AudioCmd::Preload(paths));
        }
    }

    pub fn play_sfx(&self, path: PathBuf, volume: f32, pan: StereoPan) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(AudioCmd::PlaySfx { path, volume, pan });
        }
    }

    pub fn play_click(&self, tone: ClickTone, volume: f32) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(AudioCmd::PlayClick { tone, volume });
        }
    }

    pub fn play_music(&self, path: PathBuf, volume: f32) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(AudioCmd::PlayMusic { path, volume });
        }
    }

    pub fn stop_music(&self) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(AudioCmd::StopMusic);
        }
    }

    pub fn set_music_volume(&self, volume: f32) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(AudioCmd::SetMusicVolume(volume));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regression_decode_real_letter_wav_and_panned_source() {
        let wav = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("res")
            .join("sounds")
            .join("letters")
            .join("c.wav");
        assert!(wav.is_file(), "Expected real audio sample at {:?}", wav);

        let decoded = decode_sample(&wav).expect("c.wav must decode cleanly via symphonia");
        assert!(decoded.sample_rate >= 8000);
        assert!(decoded.channels >= 1);
        assert!(decoded.samples.len() > 1000);

        // Verify Center, Left, and Right panning produce non-zero expected channels
        let center: Vec<f32> = PannedSource::new(&decoded, 1.0, StereoPan::Center).collect();
        assert_eq!(center.len() % 2, 0);
        assert!(center.iter().any(|&v| v.abs() > 0.05), "Center audio must be audible");

        let left: Vec<f32> = PannedSource::new(&decoded, 1.0, StereoPan::Left).collect();
        let l_peak = left.iter().step_by(2).map(|v| v.abs()).fold(0.0_f32, f32::max);
        let r_peak = left.iter().skip(1).step_by(2).map(|v| v.abs()).fold(0.0_f32, f32::max);
        assert!(l_peak > 0.05 && r_peak == 0.0, "Left pan must isolate left channel");
    }

    #[test]
    fn regression_all_m4a_music_and_multi_session_audio_never_drop_out() {
        let res_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("res");

        // 1. Every .m4a reward track must open and stream PCM cleanly without rodio ReadSeekSource panic
        let mut checked_tracks = 0usize;
        for tier in ["advance", "good", "great"] {
            let dir = res_dir.join("music").join(tier);
            for entry in std::fs::read_dir(&dir).expect("music tier dir").flatten() {
                let p = entry.path();
                if p.is_file() {
                    let mut src = SymphoniaSource::open(&p)
                        .unwrap_or_else(|| panic!("Failed to open music track {:?}", p));
                    let preview: Vec<f32> = src.by_ref().take(4096).collect();
                    assert!(
                        preview.len() == 4096,
                        "Expected continuous PCM samples from {:?}",
                        p
                    );
                    checked_tracks += 1;
                }
            }
        }
        assert!(checked_tracks >= 9, "Expected all bundled reward .m4a tracks");

        // 2. Full 2-session AudioEngine lifecycle: Session 1 SFX -> Applause + M4A Music -> StopMusic -> Session 2 SFX
        let engine = AudioEngine::new(true);
        let wav = res_dir.join("sounds").join("letters").join("c.wav");
        let applause = res_dir.join("misc").join("applause").join("applause.wav");
        let victory = res_dir.join("music").join("advance").join("Victory.m4a");

        engine.play_sfx(wav.clone(), 0.002, StereoPan::Center);
        engine.play_sfx(applause, 0.002, StereoPan::Center);
        engine.play_music(victory, 0.002);
        thread::sleep(Duration::from_millis(80));

        // Starting Session 2 stops reward music and plays SFX — worker channel MUST remain alive!
        engine.stop_music();
        thread::sleep(Duration::from_millis(40));
        let tx = engine.tx.as_ref().expect("audio worker enabled");
        assert!(
            tx.send(AudioCmd::PlaySfx {
                path: wav,
                volume: 0.002,
                pan: StereoPan::Center,
            })
            .is_ok(),
            "Audio worker thread must stay alive into Session 2 after M4A reward music"
        );
    }

    #[test]
    fn synthesized_click_tones_are_bounded_and_finite() {
        for tone in [ClickTone::Neutral, ClickTone::Correct, ClickTone::Incorrect] {
            let s = synthesize_click(tone);
            assert!(!s.samples.is_empty());
            assert!(s.samples.iter().all(|v| v.is_finite() && (-1.0..=1.0).contains(v)));
        }
    }
}
