//! Grabs the combinations so other windows do not get them, and acts only on
//! the ones typed on a physical keyboard.
use std::{collections::HashMap, sync::Once, thread, time::Duration};

use tokio::sync::mpsc::UnboundedSender;
use x11rb::{
    connection::Connection,
    protocol::{
        Event,
        xinput::{ConnectionExt as _, Device, EventMask, XIEventMask},
        xproto::{ConnectionExt as _, GrabMode, ModMask},
    },
    rust_connection::RustConnection,
};

use super::{Shortcut, initialize, review_open, set_taken, settings};
use crate::{
    audio::ptt,
    desktop::{InputSource, x11::XInputSources},
};

const POLL: Duration = Duration::from_millis(20);
const CAPS_LOCK: u16 = 1 << 1;
const NUM_LOCK: u16 = 1 << 4;
/// Return, keypad Enter and Escape, for the confirmation card.
const REVIEW_KEYS: [u32; 3] = [0xff0d, 0xff8d, 0xff1b];

/// Start once per process; presses arrive on `pressed`.
pub fn start(modifiers: &str, pressed: UnboundedSender<Shortcut>) {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        let Ok((connection, screen)) = x11rb::connect(None) else {
            return;
        };
        initialize(Some(modifiers));
        let spawned = thread::Builder::new()
            .name("shortcuts".into())
            .spawn(move || {
                if watch(&connection, screen, &pressed).is_err() {
                    tracing::warn!("shortcuts_stopped");
                }
                initialize(None);
            });
        if spawned.is_err() {
            initialize(None);
        }
    });
}

fn watch(
    connection: &RustConnection,
    screen: usize,
    pressed: &UnboundedSender<Shortcut>,
) -> Result<(), Box<dyn std::error::Error>> {
    let root = connection.setup().roots[screen].root;
    connection.xinput_xi_query_version(2, 2)?.reply()?;
    // Raw events name the device a key came from; the grab's events do not.
    connection
        .xinput_xi_select_events(
            root,
            &[EventMask {
                deviceid: Device::ALL_MASTER.into(),
                mask: vec![XIEventMask::RAW_KEY_PRESS],
            }],
        )?
        .check()?;
    let setup = connection.setup();
    let (first, last) = (setup.min_keycode, setup.max_keycode);
    let reply = connection
        .get_keyboard_mapping(first, last - first + 1)?
        .reply()?;
    let codes: Vec<(Shortcut, u8)> = Shortcut::ALL
        .into_iter()
        .filter_map(|shortcut| {
            (first..=last)
                .zip(reply.keysyms.chunks(usize::from(reply.keysyms_per_keycode)))
                .find(|(_, syms)| syms[0] == shortcut.keysym())
                .map(|(code, _)| (shortcut, code))
        })
        .collect();
    let review_codes: Vec<u8> = (first..=last)
        .zip(reply.keysyms.chunks(usize::from(reply.keysyms_per_keycode)))
        .filter(|(_, syms)| REVIEW_KEYS.contains(&syms[0]))
        .map(|(code, _)| code)
        .collect();
    let mut reviewing = false;
    let mut grabbed = String::new();
    let mut sources: HashMap<u32, u16> = HashMap::new();
    loop {
        let Some(now) = settings() else {
            return Ok(());
        };
        if now.modifiers != grabbed {
            connection.ungrab_key(0, root, ModMask::ANY)?;
            let mask = ptt::modifier_mask(&now.modifiers).unwrap_or_default();
            let mut taken = Vec::new();
            for &(shortcut, code) in &codes {
                let mut refused = false;
                for locks in [0, CAPS_LOCK, NUM_LOCK, CAPS_LOCK | NUM_LOCK] {
                    let grab = connection.grab_key(
                        false,
                        root,
                        ModMask::from(mask | locks),
                        code,
                        GrabMode::ASYNC,
                        GrabMode::ASYNC,
                    )?;
                    refused |= grab.check().is_err();
                }
                if refused {
                    taken.push(shortcut);
                }
            }
            set_taken(taken);
            grabbed = now.modifiers;
            // Releasing everything above took these too.
            reviewing = false;
        }
        if review_open() != reviewing {
            reviewing = !reviewing;
            for &code in &review_codes {
                for locks in [0, CAPS_LOCK, NUM_LOCK, CAPS_LOCK | NUM_LOCK] {
                    if reviewing {
                        connection
                            .grab_key(
                                false,
                                root,
                                ModMask::from(locks),
                                code,
                                GrabMode::ASYNC,
                                GrabMode::ASYNC,
                            )?
                            .ignore_error();
                    } else {
                        connection
                            .ungrab_key(code, root, ModMask::from(locks))?
                            .ignore_error();
                    }
                }
            }
        }
        connection.flush()?;
        let mut presses = Vec::new();
        while let Some(event) = connection.poll_for_event()? {
            match event {
                Event::XinputRawKeyPress(raw) => {
                    sources.insert(raw.detail, raw.sourceid);
                }
                Event::KeyPress(press) => presses.push(press.detail),
                _ => {}
            }
        }
        if !presses.is_empty() {
            let devices = XInputSources::from_devices(
                &connection
                    .xinput_xi_query_device(Device::ALL)?
                    .reply()?
                    .infos,
            );
            for code in presses {
                let physical = sources
                    .get(&u32::from(code))
                    .is_some_and(|&id| devices.classify(id) == InputSource::Physical);
                let shortcut = codes.iter().find(|(_, c)| *c == code);
                if let (true, Some(&(shortcut, _))) = (physical, shortcut)
                    && pressed.send(shortcut).is_err()
                {
                    return Ok(());
                }
            }
        }
        thread::sleep(POLL);
    }
}
