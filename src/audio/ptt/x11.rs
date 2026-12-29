//! Watches the push-to-talk shortcut on X11, and reads a new one on request.
use std::{path::PathBuf, sync::Once, sync::atomic::Ordering, thread, time::Duration};

use x11rb::{
    connection::Connection,
    protocol::{
        Event,
        xproto::{ConnectionExt as _, GrabMode, ModMask, Window},
    },
    rust_connection::RustConnection,
};

use super::{HELD, SETTINGS, Settings, settings, update};

const POLL: Duration = Duration::from_millis(15);
const ESCAPE: u32 = 0xff1b;
const CAPS_LOCK: u16 = 1 << 1;
const NUM_LOCK: u16 = 1 << 4;
/// Shift, Control, Alt and Super, as X reports them.
const MODIFIERS: [(&str, u16); 4] = [
    ("Ctrl", 1 << 2),
    ("Alt", 1 << 3),
    ("Shift", 1),
    ("Super", 1 << 6),
];
const NAMED: [(&str, u32); 9] = [
    ("Space", 0x20),
    ("Pause", 0xff13),
    ("ScrollLock", 0xff14),
    ("Insert", 0xff63),
    ("Menu", 0xff67),
    ("Home", 0xff50),
    ("End", 0xff57),
    ("RightCtrl", 0xffe4),
    ("AltGr", 0xfe03),
];

fn name(keysym: u32) -> Option<String> {
    if let Some((name, _)) = NAMED.iter().find(|(_, sym)| *sym == keysym) {
        return Some((*name).into());
    }
    match keysym {
        0xffbe..=0xffc9 => Some(format!("F{}", keysym - 0xffbd)),
        0x30..=0x39 | 0x61..=0x7a => Some(char::from_u32(keysym)?.to_ascii_uppercase().to_string()),
        _ => None,
    }
}

fn keysym(name_: &str) -> Option<u32> {
    (0x20..=0x7a)
        .chain(0xfe03..=0xffff)
        .find(|&sym| name(sym).is_some_and(|n| n.eq_ignore_ascii_case(name_)))
}

/// "Ctrl+Space" into its modifier mask and keysym.
pub(crate) fn modifier_mask(modifiers: &str) -> Option<u16> {
    modifiers.split('+').try_fold(0, |mask, part| {
        MODIFIERS
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(part.trim()))
            .map(|(_, bit)| mask | bit)
    })
}

pub(crate) fn parse(shortcut: &str) -> Option<(u16, u32)> {
    let mut parts: Vec<&str> = shortcut.split('+').map(str::trim).collect();
    let key = keysym(parts.pop()?)?;
    let mut mask = 0;
    for part in parts {
        mask |= MODIFIERS
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(part))?
            .1;
    }
    Some((mask, key))
}

fn format(mask: u16, keysym: u32) -> Option<String> {
    let mut parts: Vec<String> = MODIFIERS
        .iter()
        .filter(|(_, bit)| mask & bit != 0)
        .map(|(n, _)| (*n).into())
        .collect();
    parts.push(name(keysym)?);
    Some(parts.join("+"))
}

/// Start once per process. `save` persists a shortcut read from the keyboard.
pub fn start(enabled: bool, key: &str, config: PathBuf) {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        let Ok((connection, screen)) = x11rb::connect(None) else {
            return;
        };
        let root = connection.setup().roots[screen].root;
        *SETTINGS.lock().unwrap() = Some(Settings {
            enabled,
            key: key.into(),
            capturing: false,
            taken: false,
        });
        let spawned = thread::Builder::new()
            .name("push-to-talk".into())
            .spawn(move || {
                if watch(&connection, root, &config).is_err() {
                    tracing::warn!("push_to_talk_stopped");
                }
                *SETTINGS.lock().unwrap() = None;
            });
        if spawned.is_err() {
            *SETTINGS.lock().unwrap() = None;
        }
    });
}

/// The first keysym of every keycode.
fn keymap(connection: &RustConnection) -> Result<Vec<(u8, u32)>, Box<dyn std::error::Error>> {
    let setup = connection.setup();
    let (first, last) = (setup.min_keycode, setup.max_keycode);
    let reply = connection
        .get_keyboard_mapping(first, last - first + 1)?
        .reply()?;
    Ok((first..=last)
        .zip(reply.keysyms.chunks(usize::from(reply.keysyms_per_keycode)))
        .map(|(code, syms)| (code, syms[0]))
        .collect())
}

fn watch(
    connection: &RustConnection,
    root: Window,
    config: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let keys = keymap(connection)?;
    // The shortcut currently grabbed, and the keycode watched for release.
    let mut grabbed: Option<String> = None;
    let mut code = 0;
    let mut reading = false;
    loop {
        let Some(now) = settings() else {
            return Ok(());
        };
        if now.capturing != reading {
            reading = now.capturing;
            if reading {
                connection.ungrab_key(0, root, ModMask::ANY)?;
                grabbed = None;
                HELD.store(false, Ordering::Relaxed);
                connection
                    .grab_keyboard(false, root, 0u32, GrabMode::ASYNC, GrabMode::ASYNC)?
                    .reply()?;
            } else {
                connection.ungrab_keyboard(0u32)?;
            }
        }
        let wanted = (now.enabled && !reading).then(|| now.key.clone());
        if !reading && wanted != grabbed {
            connection.ungrab_key(0, root, ModMask::ANY)?;
            HELD.store(false, Ordering::Relaxed);
            let found = wanted.as_deref().and_then(parse).and_then(|(mask, sym)| {
                keys.iter()
                    .find(|(_, s)| *s == sym)
                    .map(|(code, _)| (mask, *code))
            });
            let mut taken = wanted.is_some() && found.is_none();
            if let Some((mask, found_code)) = found {
                code = found_code;
                // Lock keys must not stop the shortcut from working.
                for locks in [0, CAPS_LOCK, NUM_LOCK, CAPS_LOCK | NUM_LOCK] {
                    let grab = connection.grab_key(
                        false,
                        root,
                        ModMask::from(mask | locks),
                        code,
                        GrabMode::ASYNC,
                        GrabMode::ASYNC,
                    )?;
                    taken |= grab.check().is_err();
                }
            }
            update(|s| s.taken = taken);
            grabbed = wanted;
        }
        connection.flush()?;
        while let Some(event) = connection.poll_for_event()? {
            let Event::KeyPress(press) = event else {
                continue;
            };
            if !reading {
                HELD.store(true, Ordering::Relaxed);
                continue;
            }
            let sym = keys
                .iter()
                .find(|(c, _)| *c == press.detail)
                .map_or(0, |(_, s)| *s);
            let mask = MODIFIERS
                .iter()
                .fold(0, |m, (_, bit)| m | (u16::from(press.state) & bit));
            if sym == ESCAPE {
                update(|s| s.capturing = false);
            } else if let Some(shortcut) = format(mask, sym) {
                if crate::config::persist::save_push_to_talk(config, now.enabled, &shortcut)
                    .is_err()
                {
                    tracing::warn!("push_to_talk_key_not_saved");
                }
                update(|s| {
                    s.key = shortcut;
                    s.capturing = false;
                });
            }
        }
        if HELD.load(Ordering::Relaxed) {
            let down = connection.query_keymap()?.reply()?.keys;
            if down[usize::from(code / 8)] & (1 << (code % 8)) == 0 {
                HELD.store(false, Ordering::Relaxed);
            }
        }
        thread::sleep(POLL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_round_trip_between_text_and_keys() {
        for text in [
            "F9",
            "Ctrl+Space",
            "Ctrl+Alt+K",
            "RightCtrl",
            "Pause",
            "F12",
        ] {
            let (mask, sym) = parse(text).unwrap();
            assert_eq!(format(mask, sym).as_deref(), Some(text));
        }
        assert_eq!(parse("Hyper+Q"), None);
        assert_eq!(parse("Ctrl+"), None);
    }
}

/// Whether another program registered this application-style shortcut as a
/// global one, such as a dictation tool on Ctrl+Shift+S: pressing it would set
/// that program off instead of reaching the focused window. Only Ctrl chords
/// without Alt or Super are checked, because the desktop itself owns many of
/// the others and pressing those is meant to reach it.
pub(crate) fn chord_held_elsewhere(
    connection: &RustConnection,
    root: Window,
    chord: &[String],
) -> bool {
    let has = |names: &[&str]| {
        chord
            .iter()
            .any(|key| names.iter().any(|n| key.eq_ignore_ascii_case(n)))
    };
    if !has(&["ctrl", "control"]) || has(&["alt", "meta", "super", "win"]) {
        return false;
    }
    let mut mask = 0;
    let mut sym = None;
    for key in chord {
        if key.eq_ignore_ascii_case("control") {
            mask |= 1 << 2;
        } else if let Some(bit) = modifier_mask(key) {
            mask |= bit;
        } else {
            sym = keysym(key);
        }
    }
    let Some(sym) = sym else {
        return false;
    };
    let Some(code) = keycode(connection, sym) else {
        return false;
    };
    let mut held = false;
    for locks in [0, CAPS_LOCK, NUM_LOCK, CAPS_LOCK | NUM_LOCK] {
        let modifiers = ModMask::from(mask | locks);
        let grabbed = connection
            .grab_key(
                false,
                root,
                modifiers,
                code,
                GrabMode::ASYNC,
                GrabMode::ASYNC,
            )
            .ok()
            .is_some_and(|grab| grab.check().is_ok());
        if grabbed {
            if let Ok(ungrab) = connection.ungrab_key(code, root, modifiers) {
                ungrab.ignore_error();
            }
        } else {
            held = true;
        }
    }
    let _ = connection.flush();
    held
}

fn keycode(connection: &RustConnection, sym: u32) -> Option<u8> {
    let setup = connection.setup();
    let (first, last) = (setup.min_keycode, setup.max_keycode);
    let map = connection
        .get_keyboard_mapping(first, last - first + 1)
        .ok()?
        .reply()
        .ok()?;
    let width = usize::from(map.keysyms_per_keycode).max(1);
    // Letters appear lowercase in the first column of the mapping.
    let lower = char::from_u32(sym).map_or(sym, |c| c.to_ascii_lowercase() as u32);
    map.keysyms
        .chunks(width)
        .position(|syms| syms.contains(&lower) || syms.contains(&sym))
        .and_then(|at| u8::try_from(at).ok())
        .map(|at| first + at)
}
