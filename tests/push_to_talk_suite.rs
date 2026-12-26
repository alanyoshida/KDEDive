//! The global shortcut against a private X server.
//! Injects Pause and ScrollLock. Run with: cargo test --test push_to_talk_suite -- --ignored
use std::{thread::sleep, time::Duration};

use kdedive::audio::ptt;
use x11rb::{
    connection::Connection,
    protocol::{xproto::ConnectionExt as _, xtest::ConnectionExt as _},
};

fn settle() {
    sleep(Duration::from_millis(150));
}

#[test]
#[ignore = "needs a private X server"]
fn holding_the_shortcut_opens_the_microphone_and_a_new_one_is_saved() {
    let dir = std::env::temp_dir().join(format!("kdedive-ptt-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let config = dir.join("kdedive.toml");
    std::fs::write(&config, "version = 1\n[routing]\n").unwrap();

    let (x, _) = x11rb::connect(None).unwrap();
    let setup = x.setup();
    let (first, last) = (setup.min_keycode, setup.max_keycode);
    let map = x
        .get_keyboard_mapping(first, last - first + 1)
        .unwrap()
        .reply()
        .unwrap();
    let code = |sym: u32| {
        let per = usize::from(map.keysyms_per_keycode);
        first + map.keysyms.chunks(per).position(|c| c[0] == sym).unwrap() as u8
    };
    let key = |kind: u8, code: u8| {
        x.xtest_fake_input(kind, code, 0, 0u32, 0, 0, 0).unwrap();
        x.flush().unwrap();
        settle();
    };
    const PRESS: u8 = 2;
    const RELEASE: u8 = 3;
    let (pause, scroll) = (code(0xff13), code(0xff14));

    ptt::start(true, "Pause", config.clone());
    settle();
    assert!(!ptt::passing());
    key(PRESS, pause);
    assert!(ptt::passing(), "holding Pause must open the microphone");
    key(RELEASE, pause);
    assert!(!ptt::passing(), "releasing Pause must close it");

    // Reading a new shortcut, the same way the panel asks for it.
    ptt::change_key();
    settle();
    key(PRESS, scroll);
    key(RELEASE, scroll);
    assert_eq!(ptt::settings().unwrap().key, "ScrollLock");
    assert!(
        std::fs::read_to_string(&config)
            .unwrap()
            .contains("push_to_talk_key = \"ScrollLock\"")
    );
    key(PRESS, pause);
    assert!(!ptt::passing(), "the old shortcut must be free");
    key(RELEASE, pause);
    key(PRESS, scroll);
    assert!(ptt::passing());
    key(RELEASE, scroll);
    std::fs::remove_dir_all(dir).unwrap();
}
