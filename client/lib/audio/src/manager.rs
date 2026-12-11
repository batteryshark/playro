use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::bgm_retry::BgmRetry;
use crate::decode::{self, Pcm};
use crate::mixer::MixerCore;

const CACHE_EXPIRE: Duration = Duration::from_secs(15);
const SWEEP_INTERVAL: Duration = Duration::from_secs(1);

struct CacheEntry {
    pcm: Arc<Pcm>,
    last_used: Instant,
}

pub struct SoundManager {
    core: Option<Arc<Mutex<MixerCore>>>,
    _stream: Option<cpal::Stream>,
    /// pA3: the stream's error callback saw the device go (an interruption, a route change): `tick` rebuilds it
    stream_lost: Arc<std::sync::atomic::AtomicBool>,
    /// pA3: muted at start: no stream (no CoreAudio IO thread) until a volume above 0
    stream_deferred: bool,
    last_rebuild: Option<Instant>,
    cache: HashMap<String, CacheEntry>,
    failed: HashSet<String>,
    bgm_retry: BgmRetry,
    current_bgm: Option<String>,
    out_rate: u32,
    last_sweep: Instant,
    dropped_voices: u64,
    paused: bool,
    /// pA: the BGM decode in flight on a worker; a newer request (or a stop) bumps it so a stale track never plays
    bgm_generation: Arc<std::sync::atomic::AtomicU64>,
    /// pA: a track the worker failed to decode, for the retry
    bgm_failed: Arc<Mutex<Option<String>>>,
}

impl SoundManager {
    pub fn new(bgm_volume: f32, sfx_volume: f32) -> Self {
        let lost = Arc::new(std::sync::atomic::AtomicBool::new(false));
        // pA3: silent (muted runs, both volumes 0): the mixer without an output stream, opened on the first volume
        // above 0 (`set_volumes`): no CoreAudio IO thread while nothing can be heard
        if bgm_volume <= 0.0 && sfx_volume <= 0.0 {
            let rate = default_rate().unwrap_or(44100);
            tracing::info!("audio: muted: the output stream opens when a volume is raised");
            let mut m = Self::disabled();
            m.core = Some(Arc::new(Mutex::new(MixerCore::new(rate, bgm_volume, sfx_volume))));
            m.out_rate = rate;
            m.stream_deferred = true;
            return m;
        }
        let core = |rate| Arc::new(Mutex::new(MixerCore::new(rate, bgm_volume, sfx_volume)));
        match init_stream(core, lost.clone()) {
            Ok((core, stream, out_rate)) => Self {
                core: Some(core),
                _stream: Some(stream),
                stream_lost: lost,
                stream_deferred: false,
                last_rebuild: None,
                cache: HashMap::new(),
                failed: HashSet::new(),
                bgm_retry: BgmRetry::default(),
                current_bgm: None,
                out_rate,
                last_sweep: Instant::now(),
                dropped_voices: 0,
                paused: false,
                bgm_generation: Default::default(),
                bgm_failed: Default::default(),
            },
            Err(e) => {
                tracing::warn!("audio disabled: {e}");
                Self::disabled()
            }
        }
    }

    /// pA3: a new output stream for the existing mixer (its voices kept when the rate is the same); the old stream
    /// is dropped (stopped, its IO thread ended) before the new one starts
    fn reopen_stream(&mut self, why: &str) {
        let Some(old_core) = self.core.clone() else { return };
        self._stream = None;
        self.stream_lost.store(false, std::sync::atomic::Ordering::SeqCst);
        self.last_rebuild = Some(Instant::now());
        let old_rate = self.out_rate;
        let (bgm, sfx) = old_core.lock().map(|c| c.masters()).unwrap_or((1.0, 1.0));
        let make = |rate: u32| {
            if rate == old_rate {
                old_core.clone()
            } else {
                Arc::new(Mutex::new(MixerCore::new(rate, bgm, sfx)))
            }
        };
        match init_stream(make, self.stream_lost.clone()) {
            Ok((core, stream, rate)) => {
                if rate != old_rate {
                    // the decoded sounds are at the old rate: decoded again; the track restarts on the next request
                    self.cache.clear();
                    self.current_bgm = None;
                }
                core.lock().map(|mut c| c.set_paused(self.paused)).ok();
                if self.paused {
                    let _ = stream.pause();
                }
                self.core = Some(core);
                self.out_rate = rate;
                self._stream = Some(stream);
                self.stream_deferred = false;
                tracing::info!("audio: output stream opened ({why}; {rate} Hz)");
            }
            Err(e) => tracing::warn!("audio: output stream not opened ({why}): {e}"),
        }
    }

    pub fn disabled() -> Self {
        Self {
            core: None,
            _stream: None,
            stream_lost: Default::default(),
            stream_deferred: false,
            last_rebuild: None,
            cache: HashMap::new(),
            failed: HashSet::new(),
            bgm_retry: BgmRetry::default(),
            current_bgm: None,
            out_rate: 44100,
            last_sweep: Instant::now(),
            dropped_voices: 0,
            paused: false,
            bgm_generation: Default::default(),
            bgm_failed: Default::default(),
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.core.is_some()
    }

    pub fn play_sfx(
        &mut self,
        key: &str,
        gain: f32,
        pan: f32,
        load: impl FnOnce() -> Option<Vec<u8>>,
    ) {
        let Some(core) = &self.core else { return };
        // A paused mixer never advances a voice cursor, so anything accepted here
        // would sit at frame 0 and burst out together on resume.
        if self.paused {
            return;
        }
        if self.failed.contains(key) {
            return;
        }
        let now = Instant::now();
        let pcm = if let Some(entry) = self.cache.get_mut(key) {
            entry.last_used = now;
            entry.pcm.clone()
        } else {
            let Some(bytes) = load() else {
                tracing::warn!("sound not found: {key}");
                self.failed.insert(key.to_string());
                return;
            };
            match decode::decode(&bytes, self.out_rate) {
                Ok(pcm) => {
                    let pcm = Arc::new(pcm);
                    self.cache.insert(
                        key.to_string(),
                        CacheEntry {
                            pcm: pcm.clone(),
                            last_used: now,
                        },
                    );
                    pcm
                }
                Err(e) => {
                    tracing::warn!("failed to decode sound {key}: {e}");
                    self.failed.insert(key.to_string());
                    return;
                }
            }
        };
        if !core.lock().unwrap().play(pcm, gain, pan) {
            self.dropped_voices += 1;
            tracing::trace!(
                "sfx voice pool full, dropped {key} ({} total)",
                self.dropped_voices
            );
        }
    }

    pub fn play_bgm(&mut self, key: &str, load: impl FnOnce() -> Option<Vec<u8>>) {
        let Some(core) = &self.core else { return };
        if self.current_bgm.as_deref() == Some(key) {
            return;
        }
        let Some(bytes) = load() else {
            tracing::warn!("bgm not found: {key}");
            self.bgm_retry.schedule(key, Instant::now());
            return;
        };
        // pA: an MP3 decodes in 40-100 ms: on a worker, so a map change's frame does not wait for it
        use std::sync::atomic::Ordering;
        let generation = self.bgm_generation.fetch_add(1, Ordering::SeqCst) + 1;
        self.current_bgm = Some(key.to_string());
        self.bgm_retry.clear();
        let (core, current, failed) = (core.clone(), self.bgm_generation.clone(), self.bgm_failed.clone());
        let (key, out_rate) = (key.to_string(), self.out_rate);
        let job = std::thread::Builder::new().name("bgm-decode".into()).spawn(move || {
            let decoded = decode::decode(&bytes, out_rate);
            if current.load(Ordering::SeqCst) != generation {
                return;
            }
            match decoded {
                Ok(pcm) => {
                    if let Ok(mut core) = core.lock()
                        && current.load(Ordering::SeqCst) == generation
                    {
                        core.play_bgm(Arc::new(pcm));
                    }
                }
                Err(e) => {
                    tracing::warn!("failed to decode bgm {key}: {e}");
                    if let Ok(mut failed) = failed.lock() {
                        *failed = Some(key);
                    }
                }
            }
        });
        if let Err(e) = job {
            tracing::warn!("bgm: no decode thread: {e}");
        }
    }

    /// The track to re-attempt, once its retry interval has elapsed.
    pub fn take_bgm_retry(&mut self) -> Option<String> {
        let failed = self.bgm_failed.lock().ok().and_then(|mut f| f.take());
        if let Some(key) = failed
            && self.current_bgm.as_deref() == Some(key.as_str())
        {
            self.current_bgm = None;
            self.bgm_retry.schedule(&key, Instant::now());
        }
        self.bgm_retry.take_due(Instant::now())
    }

    pub fn stop_bgm(&mut self) {
        self.bgm_generation
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if let Some(core) = &self.core {
            core.lock().unwrap().stop_bgm();
        }
        self.current_bgm = None;
        self.bgm_retry.clear();
    }

    pub fn stop_all_sfx(&mut self) {
        if let Some(core) = &self.core {
            core.lock().unwrap().stop_all_sfx();
        }
    }

    pub fn set_stereo(&mut self, stereo: bool) {
        if let Some(core) = &self.core {
            core.lock().unwrap().set_stereo(stereo);
        }
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        if let Some(core) = &self.core {
            core.lock().unwrap().set_paused(paused);
        }
        // pA3: the stream itself stopped while paused (focus lost, the background): CoreAudio's IO thread idle
        if let Some(stream) = &self._stream {
            let result = if paused { stream.pause().map_err(|e| e.to_string()) } else { stream.play().map_err(|e| e.to_string()) };
            if let Err(e) = result {
                tracing::warn!("audio: stream {}: {e}", if paused { "pause" } else { "play" });
            }
        }
    }

    pub fn set_volumes(&mut self, bgm: f32, sfx: f32) {
        if let Some(core) = &self.core {
            core.lock().unwrap().set_masters(bgm, sfx);
        }
        if self.stream_deferred && (bgm > 0.0 || sfx > 0.0) {
            // the effects asked for while nothing rendered would all start at once
            self.stop_all_sfx();
            self.reopen_stream("a volume raised");
        }
    }

    pub fn tick(&mut self) {
        let now = Instant::now();
        // pA3: the device went away (error callback): a new stream, at most every 2 s
        if self.stream_lost.load(std::sync::atomic::Ordering::SeqCst)
            && self.last_rebuild.is_none_or(|t| now.duration_since(t) >= Duration::from_secs(2))
        {
            self.reopen_stream("the device was lost");
        }
        if now.duration_since(self.last_sweep) >= SWEEP_INTERVAL {
            self.last_sweep = now;
            self.sweep(now);
        }
    }

    fn sweep(&mut self, now: Instant) {
        self.cache
            .retain(|_, entry| now.duration_since(entry.last_used) < CACHE_EXPIRE);
    }
}

/// The default output device's sample rate (the muted start's mixer)
fn default_rate() -> Option<u32> {
    let device = cpal::default_host().default_output_device()?;
    Some(device.default_output_config().ok()?.sample_rate().0)
}

/// Opens the default output device; `core` gives the mixer for its rate. The error callback flags `lost` for a
/// device that is gone (`tick` rebuilds); the render callback never unwinds into CoreAudio.
fn init_stream(
    core: impl FnOnce(u32) -> Arc<Mutex<MixerCore>>,
    lost: Arc<std::sync::atomic::AtomicBool>,
) -> Result<(Arc<Mutex<MixerCore>>, cpal::Stream, u32), String> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or("no output device".to_string())?;
    let default = device.default_output_config().map_err(|e| e.to_string())?;
    let config = if default.sample_format() == cpal::SampleFormat::F32 {
        default
    } else {
        device
            .supported_output_configs()
            .map_err(|e| e.to_string())?
            .find(|c| c.sample_format() == cpal::SampleFormat::F32)
            .map(|c| c.with_max_sample_rate())
            .ok_or("no f32 output config".to_string())?
    };
    let out_rate = config.sample_rate().0;
    let out_channels = config.channels() as usize;
    let core = core(out_rate);
    let cb_core = core.clone();
    let stream = device
        .build_output_stream(
            &config.config(),
            move |data: &mut [f32], _| {
                let rendered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match cb_core.try_lock() {
                    Ok(mut mixer) => mixer.render(data, out_channels),
                    Err(_) => data.fill(0.0),
                }));
                if rendered.is_err() {
                    data.fill(0.0);
                }
            },
            move |e| {
                tracing::warn!("audio stream error: {e}");
                if matches!(e, cpal::StreamError::DeviceNotAvailable) {
                    lost.store(true, std::sync::atomic::Ordering::SeqCst);
                }
            },
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((core, stream, out_rate))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_sweep_expires_stale_entries_but_arc_stays_alive() {
        let mut m = SoundManager::disabled();
        let pcm = Arc::new(Pcm {
            samples: vec![0.0; 10],
            channels: 1,
        });
        let playing = pcm.clone();
        let now = Instant::now();
        m.cache.insert(
            "old.wav".into(),
            CacheEntry {
                pcm,
                last_used: now - Duration::from_secs(20),
            },
        );
        m.cache.insert(
            "fresh.wav".into(),
            CacheEntry {
                pcm: Arc::new(Pcm {
                    samples: vec![0.0; 10],
                    channels: 1,
                }),
                last_used: now,
            },
        );
        m.sweep(now);
        assert!(!m.cache.contains_key("old.wav"));
        assert!(m.cache.contains_key("fresh.wav"));
        assert_eq!(playing.frames(), 10);
    }

    /// A mixer-backed manager with no output stream.
    fn silent(out_rate: u32) -> SoundManager {
        let mut m = SoundManager::disabled();
        m.core = Some(Arc::new(Mutex::new(MixerCore::new(out_rate, 1.0, 1.0))));
        m.out_rate = out_rate;
        m
    }

    fn active_voices(m: &SoundManager) -> usize {
        m.core.as_ref().unwrap().lock().unwrap().active_sfx_voices()
    }

    #[test]
    fn sfx_requested_while_paused_is_discarded_not_deferred() {
        let mut m = silent(22050);
        let wav = || Some(crate::decode::wav_pcm16(22050, 1, 2205));

        m.set_paused(true);
        for _ in 0..5 {
            m.play_sfx("hit.wav", 1.0, 0.0, wav);
        }
        assert_eq!(active_voices(&m), 0);
        assert!(m.cache.is_empty());

        m.set_paused(false);
        m.play_sfx("hit.wav", 1.0, 0.0, wav);
        assert_eq!(active_voices(&m), 1);
    }

    #[test]
    fn disabled_manager_is_noop() {
        let mut m = SoundManager::disabled();
        assert!(!m.is_enabled());
        m.play_sfx("x.wav", 1.0, 0.0, || Some(vec![0u8; 4]));
        m.play_bgm("01.mp3", || None);
        m.stop_bgm();
        m.set_volumes(0.5, 0.5);
        m.tick();
        assert!(m.cache.is_empty());
    }
}
