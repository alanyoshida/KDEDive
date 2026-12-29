//! Push-to-talk: audio reaches recognition only while a global key is held.
//!
//! One process has one microphone and one shortcut, so the state is global.
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

use futures::StreamExt as _;

mod x11;
pub use x11::start;
pub(crate) use x11::{chord_held_elsewhere, modifier_mask, parse};

use crate::models::{Input, Pcm};

pub const DEFAULT_KEY: &str = "F9";
/// Pause that ends a sentence while the key is held, so hesitating is safe.
pub const PAUSE_MS: u64 = 4_000;
/// Silence appended on release, a little longer than the pause.
const TAIL: usize = (PAUSE_MS as usize + 200) * 16;

static HELD: AtomicBool = AtomicBool::new(false);
static CONFIRM: AtomicBool = AtomicBool::new(false);

/// Whether what was recognised is shown for approval before it is acted on.
pub fn confirms_speech() -> bool {
    CONFIRM.load(Ordering::Relaxed)
}

pub fn set_confirms_speech(on: bool) {
    CONFIRM.store(on, Ordering::Relaxed);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub enabled: bool,
    pub key: String,
    /// The next key pressed becomes the shortcut.
    pub capturing: bool,
    /// Another program already owns the shortcut.
    pub taken: bool,
}

static SETTINGS: Mutex<Option<Settings>> = Mutex::new(None);

/// `None` until the key watcher runs, which hides the panel rows.
pub fn settings() -> Option<Settings> {
    SETTINGS.lock().unwrap().clone()
}

pub(crate) fn update(change: impl FnOnce(&mut Settings)) {
    if let Some(settings) = SETTINGS.lock().unwrap().as_mut() {
        change(settings);
    }
}

/// Read the next key pressed as the shortcut, or give up if already waiting.
pub fn change_key() {
    update(|s| s.capturing = !s.capturing);
}

pub fn enabled() -> bool {
    SETTINGS.lock().unwrap().as_ref().is_some_and(|s| s.enabled)
}

/// The key is down, or the microphone is open all the time.
pub fn passing() -> bool {
    !enabled() || HELD.load(Ordering::Relaxed)
}

/// Forwards audio while held, then one stretch of silence so the sentence ends
/// as soon as the key is released.
#[derive(Default)]
struct Gate {
    open: bool,
    samples: usize,
    peak: u16,
}

impl Gate {
    fn step(&mut self, enabled: bool, held: bool, chunk: Pcm) -> Option<Pcm> {
        if !enabled || held {
            self.open = enabled;
            if enabled {
                self.samples += chunk.len();
                self.peak = chunk.iter().fold(self.peak, |p, s| p.max(s.unsigned_abs()));
            }
            return Some(chunk);
        }
        std::mem::take(&mut self.open).then(|| {
            // Tells a silent or closed microphone from a failed transcription.
            tracing::warn!(
                held_ms = std::mem::take(&mut self.samples) / 16,
                peak = std::mem::take(&mut self.peak),
                "push_to_talk_captured"
            );
            vec![0; TAIL]
        })
    }
}

pub(crate) fn gate(pcm: Input<Pcm>) -> Input<Pcm> {
    let mut gate = Gate::default();
    pcm.filter_map(move |chunk| {
        let out = gate.step(enabled(), HELD.load(Ordering::Relaxed), chunk);
        futures::future::ready(out)
    })
    .boxed()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_passes_only_while_held_and_release_ends_the_sentence() {
        let mut gate = Gate::default();
        assert_eq!(gate.step(true, false, vec![1]), None);
        assert_eq!(gate.step(true, true, vec![2]), Some(vec![2]));
        assert_eq!(gate.step(true, false, vec![3]), Some(vec![0; TAIL]));
        assert_eq!(gate.step(true, false, vec![4]), None);
        assert_eq!(gate.step(false, false, vec![5]), Some(vec![5]));
    }
}
