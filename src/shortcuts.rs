//! Global keyboard shortcuts for the panel's buttons.
//!
//! The modifiers are the user's choice; the last key of each is fixed. Only
//! keys typed on a real keyboard count, never injected ones.
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

use crate::audio::ptt;

mod x11;
pub use x11::start;

pub const DEFAULT_MODIFIERS: &str = "Ctrl+Alt";
pub const CHOICES: [&str; 5] = [
    "Ctrl+Alt",
    "Ctrl+Shift",
    "Ctrl+Alt+Shift",
    "Super+Alt",
    "Super+Ctrl",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    Menu,
    StopResume,
    Microphone,
    TalkMode,
    Reset,
    Console,
    Quit,
}

impl Shortcut {
    pub const ALL: [Self; 7] = [
        Self::Menu,
        Self::StopResume,
        Self::Microphone,
        Self::TalkMode,
        Self::Reset,
        Self::Console,
        Self::Quit,
    ];

    pub fn letter(self) -> char {
        match self {
            Self::Menu => 'P',
            Self::StopResume => 'S',
            Self::Microphone => 'M',
            Self::TalkMode => 'K',
            Self::Reset => 'N',
            Self::Console => 'C',
            Self::Quit => 'Q',
        }
    }

    pub fn keysym(self) -> u32 {
        u32::from(self.letter().to_ascii_lowercase())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub modifiers: String,
    /// Combinations another program already owns.
    pub taken: Vec<Shortcut>,
}

impl Settings {
    pub fn keys(&self, shortcut: Shortcut) -> String {
        format!("{}+{}", self.modifiers, shortcut.letter())
    }
}

static SETTINGS: Mutex<Option<Settings>> = Mutex::new(None);
static REVIEW_OPEN: AtomicBool = AtomicBool::new(false);

/// While a confirmation card is up, Enter and Esc belong to it, so the window
/// underneath must not receive them.
pub(crate) fn set_review_open(open: bool) {
    REVIEW_OPEN.store(open, Ordering::Relaxed);
}

fn review_open() -> bool {
    REVIEW_OPEN.load(Ordering::Relaxed)
}

/// `None` until the watcher runs, which hides the panel rows.
pub fn settings() -> Option<Settings> {
    SETTINGS.lock().unwrap().clone()
}

/// A choice from [`CHOICES`]; anything else falls back to the default.
pub fn valid_modifiers(modifiers: &str) -> &'static str {
    CHOICES
        .into_iter()
        .find(|c| c.eq_ignore_ascii_case(modifiers.trim()))
        .unwrap_or(DEFAULT_MODIFIERS)
}

pub fn set_modifiers(modifiers: &str) {
    if let Some(settings) = SETTINGS.lock().unwrap().as_mut() {
        settings.modifiers = valid_modifiers(modifiers).into();
        settings.taken.clear();
    }
}

pub(crate) fn initialize(modifiers: Option<&str>) {
    *SETTINGS.lock().unwrap() = modifiers.map(|m| Settings {
        modifiers: valid_modifiers(m).into(),
        taken: Vec::new(),
    });
}

pub(crate) fn set_taken(taken: Vec<Shortcut>) {
    if let Some(settings) = SETTINGS.lock().unwrap().as_mut() {
        settings.taken = taken;
    }
}

/// Whether this key, with these X modifiers held, is one of KDEDive's own, so
/// pressing it is not the user taking the desktop back.
pub fn claims(keysym: u32, mask: u16) -> bool {
    let shortcut = settings().is_some_and(|s| {
        ptt::modifier_mask(&s.modifiers) == Some(mask)
            && Shortcut::ALL.iter().any(|k| k.keysym() == keysym)
    });
    let talk =
        ptt::settings().is_some_and(|t| t.enabled && ptt::parse(&t.key) == Some((mask, keysym)));
    shortcut || talk
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers_are_limited_to_the_choices_and_each_parses() {
        assert_eq!(valid_modifiers("ctrl+shift"), "Ctrl+Shift");
        assert_eq!(valid_modifiers("Hyper"), DEFAULT_MODIFIERS);
        assert_eq!(valid_modifiers(""), DEFAULT_MODIFIERS);
        for choice in CHOICES {
            assert!(ptt::modifier_mask(choice).is_some(), "{choice}");
        }
    }

    #[test]
    fn every_button_has_its_own_letter() {
        let mut letters: Vec<char> = Shortcut::ALL.iter().map(|s| s.letter()).collect();
        letters.sort_unstable();
        letters.dedup();
        assert_eq!(letters.len(), Shortcut::ALL.len());
    }
}
