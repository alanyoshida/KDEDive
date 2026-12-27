//! A short-lived record of one machine's sessions, for finding out why the
//! agent did something: what it was shown, what it thought, asked and got back.
//! Off unless `control.debug_captures` is set. It holds whatever was on screen,
//! so it is private to the user, expires, and never leaves the computer.
use std::{
    fs,
    io::Write as _,
    os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use crate::desktop::Observation;

const KEEP: Duration = Duration::from_secs(24 * 60 * 60);
const MAX_CAPTURES: usize = 300;
const MAX_TEXT: usize = 8_000;

struct State {
    dir: PathBuf,
    /// The raster last written, so an unchanged one is not written twice.
    last: usize,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// Start recording into `dir`, readable by the owner only.
pub fn enable(dir: PathBuf) {
    if fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .is_err()
    {
        tracing::warn!("debug_folder_not_created");
        return;
    }
    prune(&dir, SystemTime::now());
    if let Ok(mut state) = STATE.lock() {
        *state = Some(State { dir, last: 0 });
    }
}

pub(crate) fn enabled() -> bool {
    STATE.lock().is_ok_and(|state| state.is_some())
}

/// Add one line to the day's timeline.
pub(crate) fn note(kind: &str, text: &str) {
    let Ok(state) = STATE.lock() else { return };
    if let Some(state) = state.as_ref() {
        write_line(&state.dir, kind, text);
    }
}

/// Keep a screenshot the model was shown and name it in the timeline.
pub(crate) fn capture(observation: &Observation) {
    let Ok(mut state) = STATE.lock() else { return };
    let Some(state) = state.as_mut() else { return };
    let raster = Arc::as_ptr(&observation.frame) as usize;
    if state.last == raster {
        return;
    }
    state.last = raster;
    let name = format!("{}.png", now().as_millis());
    let window = observation
        .active_window
        .as_ref()
        .map_or("", |w| w.title.as_str());
    write_line(&state.dir, "viu", &format!("{name} janela={window:?}"));
    save(state.dir.join(name), observation.frame.clone());
}

/// A confirmation was cancelled: keep both screens and say where they differ.
pub(crate) fn rejected(reason: &str, before: &Observation, after: &Observation) {
    let Ok(state) = STATE.lock() else { return };
    let Some(state) = state.as_ref() else { return };
    let millis = now().as_millis();
    let names = [
        format!("{millis}-antes.png"),
        format!("{millis}-depois.png"),
    ];
    let window = |o: &Observation| {
        o.active_window
            .as_ref()
            .map(|w| (w.title.clone(), w.bounds))
    };
    write_line(
        &state.dir,
        "confirmacao_cancelada",
        &format!(
            "{reason}; {} {}; diferença={}; janela antes={:?} depois={:?}",
            names[0],
            names[1],
            difference(&before.frame, &after.frame),
            window(before),
            window(after),
        ),
    );
    for (name, frame) in names.into_iter().zip([&before.frame, &after.frame]) {
        save(state.dir.join(name), frame.clone());
    }
}

/// Size and box of the changed pixels, in the picture's own coordinates.
fn difference(before: &image::RgbaImage, after: &image::RgbaImage) -> String {
    if before.dimensions() != after.dimensions() {
        return "tamanho da captura mudou".into();
    }
    let (mut count, mut left, mut top, mut right, mut bottom) = (0u64, u32::MAX, u32::MAX, 0, 0);
    for ((x, y, a), b) in before.enumerate_pixels().zip(after.pixels()) {
        if a != b {
            count += 1;
            (left, top) = (left.min(x), top.min(y));
            (right, bottom) = (right.max(x), bottom.max(y));
        }
    }
    if count == 0 {
        "nenhum pixel".into()
    } else {
        format!("{count} pixels entre ({left},{top}) e ({right},{bottom})")
    }
}

/// Encode off the owner's loop, which cannot wait for it.
fn save(path: PathBuf, frame: Arc<image::RgbaImage>) {
    std::thread::spawn(move || {
        let mut png = std::io::Cursor::new(Vec::new());
        if frame.write_to(&mut png, image::ImageFormat::Png).is_ok()
            && create(&path, false)
                .and_then(|mut file| file.write_all(png.get_ref()))
                .is_err()
        {
            tracing::warn!("debug_capture_not_written");
        }
        if let Some(dir) = path.parent() {
            prune(dir, SystemTime::now());
        }
    });
}

fn now() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

fn create(path: &Path, append: bool) -> std::io::Result<fs::File> {
    fs::OpenOptions::new()
        .write(true)
        .create(true)
        .append(append)
        .mode(0o600)
        .open(path)
}

fn write_line(dir: &Path, kind: &str, text: &str) {
    let now = now();
    let seconds = now.as_secs() as libc::time_t;
    // SAFETY: localtime_r fills the zeroed struct it is given.
    let local = unsafe {
        let mut local: libc::tm = std::mem::zeroed();
        libc::localtime_r(&seconds, &mut local);
        local
    };
    let text: String = text.chars().take(MAX_TEXT).collect();
    let line = format!(
        "{:02}:{:02}:{:02}.{:03} {kind}: {}\n",
        local.tm_hour,
        local.tm_min,
        local.tm_sec,
        now.subsec_millis(),
        text.replace('\n', "\n    ")
    );
    let day = format!(
        "{:04}-{:02}-{:02}.log",
        local.tm_year + 1900,
        local.tm_mon + 1,
        local.tm_mday
    );
    if create(&dir.join(day), true)
        .and_then(|mut file| file.write_all(line.as_bytes()))
        .is_err()
    {
        tracing::warn!("debug_note_not_written");
    }
}

/// Drop what is older than a day, and the oldest screenshots past the limit.
fn prune(dir: &Path, now: SystemTime) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut captures = Vec::new();
    for path in entries.flatten().map(|entry| entry.path()) {
        let kind = path.extension().and_then(|e| e.to_str());
        if !matches!(kind, Some("png" | "log")) {
            continue;
        }
        let expired = fs::metadata(&path)
            .and_then(|m| m.modified())
            .is_ok_and(|at| now.duration_since(at).is_ok_and(|age| age > KEEP));
        if expired {
            let _ = fs::remove_file(path);
        } else if kind == Some("png") {
            captures.push(path);
        }
    }
    captures.sort();
    let excess = captures.len().saturating_sub(MAX_CAPTURES);
    for path in &captures[..excess] {
        let _ = fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt as _;

    #[test]
    fn records_are_private_and_expire() {
        let dir = tempfile::tempdir().unwrap();
        write_line(dir.path(), "pedido", "abrir\no Kate");
        for n in 0..MAX_CAPTURES + 2 {
            create(&dir.path().join(format!("{n:06}.png")), false).unwrap();
        }
        fs::write(dir.path().join("keep.txt"), "mine").unwrap();
        prune(dir.path(), SystemTime::now());
        assert!(!dir.path().join("000001.png").exists());
        assert!(dir.path().join("000002.png").exists());
        let log = fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|e| e == "log"))
            .unwrap();
        assert_eq!(
            fs::metadata(&log).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert!(
            fs::read_to_string(&log)
                .unwrap()
                .contains("pedido: abrir\n    o Kate")
        );
        prune(dir.path(), SystemTime::now() + KEEP + KEEP);
        assert!(!log.exists() && !dir.path().join("000002.png").exists());
        assert!(dir.path().join("keep.txt").exists());
    }

    #[test]
    fn a_cancelled_confirmation_says_where_the_screen_changed() {
        let before = image::RgbaImage::new(8, 8);
        let mut after = before.clone();
        assert_eq!(difference(&before, &after), "nenhum pixel");
        after.put_pixel(2, 3, image::Rgba([1, 2, 3, 4]));
        after.put_pixel(5, 4, image::Rgba([1, 2, 3, 4]));
        assert_eq!(difference(&before, &after), "2 pixels entre (2,3) e (5,4)");
    }
}
