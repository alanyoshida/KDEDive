//! Recent microphone loudness, for the panel's live wave.
//!
//! One process has one capture, so the history is process-wide.
use std::{
    collections::VecDeque,
    sync::Mutex,
    time::{Duration, Instant},
};

/// Bars kept: 20 ms each, a little under half a second.
pub const BARS: usize = 22;

struct Meter {
    history: VecDeque<f32>,
    heard_at: Option<Instant>,
}

impl Meter {
    const fn new() -> Self {
        Self {
            history: VecDeque::new(),
            heard_at: None,
        }
    }

    fn record(&mut self, samples: &[i16], now: Instant) {
        if self.history.len() == BARS {
            self.history.pop_front();
        }
        self.history.push_back(loudness(samples));
        self.heard_at = Some(now);
    }

    fn live(&self, now: Instant) -> bool {
        self.heard_at
            .is_some_and(|at| now.saturating_duration_since(at) < Duration::from_millis(500))
    }

    fn levels(&self) -> [f32; BARS] {
        let mut out = [0.; BARS];
        let start = BARS - self.history.len();
        for (slot, &level) in out[start..].iter_mut().zip(&self.history) {
            *slot = level;
        }
        out
    }
}

static METER: Mutex<Meter> = Mutex::new(Meter::new());

/// Loudness from 0 (silence) to 1, on a decibel scale from -55 to -15 dBFS.
fn loudness(samples: &[i16]) -> f32 {
    let energy: f64 = samples.iter().map(|&s| f64::from(s).powi(2)).sum();
    let rms = (energy / samples.len().max(1) as f64).sqrt() / f64::from(i16::MAX);
    ((20. * rms.max(1e-6).log10() + 55.) / 40.).clamp(0., 1.) as f32
}

pub fn record(samples: &[i16]) {
    // Capture tests run beside panel tests that expect a closed microphone.
    if cfg!(test) {
        return;
    }
    // With push-to-talk, the wave stays flat until the key is down.
    let flat = [0; 320];
    let samples = if super::ptt::passing() {
        samples
    } else {
        &flat
    };
    METER.lock().unwrap().record(samples, Instant::now());
}

/// Audio is arriving, so the wave has something to follow.
pub fn live() -> bool {
    METER.lock().unwrap().live(Instant::now())
}

/// Oldest first, always `BARS` long.
pub fn levels() -> [f32; BARS] {
    METER.lock().unwrap().levels()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_is_flat_and_louder_speech_is_taller() {
        assert_eq!(loudness(&[0; 320]), 0.);
        let quiet = loudness(&[300; 320]);
        let loud = loudness(&[3_000; 320]);
        assert!(quiet > 0. && loud > quiet && loud <= 1.);
        assert_eq!(loudness(&[i16::MAX; 320]), 1.);
    }

    #[test]
    fn newest_block_is_the_last_bar_and_the_meter_goes_idle() {
        let mut meter = Meter::new();
        let now = Instant::now();
        assert!(!meter.live(now));
        meter.record(&[0; 320], now);
        meter.record(&[i16::MAX; 320], now);
        assert!(meter.live(now));
        assert!(!meter.live(now + Duration::from_secs(1)));
        assert_eq!(meter.levels()[BARS - 1], 1.);
        assert_eq!(meter.levels()[0], 0.);
    }
}
