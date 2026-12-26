//! The installer never changes the system without an explicit yes.
use std::process::{Command, Stdio};

fn run(args: &[&str]) -> (bool, String) {
    let output = Command::new("sh")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/install.sh"))
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    (output.status.success(), text)
}

#[test]
fn without_a_terminal_it_installs_no_packages_and_no_voice_servers() {
    let (_, text) = run(&["--dry-run"]);
    assert!(!text.contains("+ sudo"), "{text}");
    assert!(!text.contains("+ docker"), "{text}");
}

#[test]
fn the_application_menu_entry_is_part_of_the_installation() {
    let (_, text) = run(&["--dry-run"]);
    assert!(text.contains("kdedive-app.desktop"), "{text}");
    assert!(text.contains("kdedive.svg"), "{text}");
}

#[test]
fn unknown_options_are_refused() {
    assert!(!run(&["--forca"]).0);
}
