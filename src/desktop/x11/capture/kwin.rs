//! One window with the frame KWin draws, through the same service Spectacle
//! uses. KDEDive declares it in its desktop entry; without that KWin refuses.

#[cfg(any(feature = "tray", feature = "wayland"))]
use std::time::Duration;

use super::*;

/// A frame or two for KWin. After this the HUD is hidden as before.
#[cfg(any(feature = "tray", feature = "wayland"))]
const LIMIT: Duration = Duration::from_millis(400);
/// Larger than any window on a real screen, in bytes. The portal has the same.
#[cfg(any(feature = "tray", feature = "wayland"))]
const IMAGE_LIMIT: usize = 128 * 1024 * 1024;
/// Effects that leave every window where it is. The others can move or cover
/// them, and then the windows' own pixels are not what the user sees. Some of
/// these change colors: `behind` compares those with the screen around the HUD.
/// The popup effects can stay active long after the last popup moved.
const HARMLESS: [&str; 7] = [
    "blur",
    "contrast",
    "dialogparent",
    "fadingpopups",
    "screenedge",
    "slidingpopups",
    "startupfeedback",
];
static REFUSED: AtomicBool = AtomicBool::new(false);

/// False once KWin said that this program may not capture windows.
pub(super) fn available() -> bool {
    cfg!(any(feature = "tray", feature = "wayland")) && !REFUSED.load(Ordering::Relaxed)
}

/// True when KWin manages the screen, so its frames and effects count.
pub(super) fn manages(c: &RustConnection, root: Window) -> XResult<bool> {
    let atom = |name: &[u8]| c.intern_atom(false, name);
    let (check, name) = (atom(b"_NET_SUPPORTING_WM_CHECK")?, atom(b"_NET_WM_NAME")?);
    let (check, name) = (check.reply()?.atom, name.reply()?.atom);
    let manager = c
        .get_property(false, root, check, AtomEnum::WINDOW, 0, 1)?
        .reply()?;
    let Some(manager) = manager.value32().and_then(|mut v| v.next()) else {
        return Ok(false);
    };
    // The window can be a leftover of a manager that is gone.
    let name = c.get_property(false, manager, name, AtomEnum::ANY, 0, 16)?;
    Ok(name.reply().is_ok_and(|name| name.value == b"KWin"))
}

/// An error while KWin shows something else than the windows in their places,
/// such as the Overview or the magnifier. True while it darkens the windows
/// that wait for a dialog.
pub(super) fn only_windows() -> XResult<bool> {
    let active = effects()?;
    match other_view(&active) {
        Some(effect) => Err(format!("KWin effect {effect} is active").into()),
        None => Ok(active.iter().any(|e| e == "dialogparent")),
    }
}

fn other_view(active: &[String]) -> Option<&String> {
    active.iter().find(|e| !HARMLESS.contains(&e.as_str()))
}

/// Bring any of the formats KWin can answer with to premultiplied alpha.
#[cfg_attr(not(any(feature = "tray", feature = "wayland")), allow(dead_code))]
fn premultiplied(format: u32, data: &mut [u8]) -> XResult<()> {
    match format {
        // QImage::Format_RGB32
        4 => data.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255),
        // Format_ARGB32
        5 => {
            for pixel in data.as_chunks_mut::<4>().0 {
                let alpha = u32::from(pixel[3]);
                for value in &mut pixel[..3] {
                    *value = ((u32::from(*value) * alpha + 127) / 255) as u8;
                }
            }
        }
        // Format_ARGB32_Premultiplied
        6 => {}
        _ => return Err("unknown KWin image format".into()),
    }
    Ok(())
}

#[cfg(any(feature = "tray", feature = "wayland"))]
mod service {
    use std::{
        collections::HashMap,
        io::Read as _,
        os::fd::AsFd as _,
        sync::{LazyLock, mpsc},
    };

    use zbus::{Fd, OwnedVariant, Variant};

    use super::*;

    type Image = (u32, u32, Vec<u8>);
    type Reply<T> = mpsc::Sender<Result<T, String>>;
    enum Request {
        /// A window and the bytes its image must have.
        Image(Window, usize, Reply<Image>),
        Effects(Reply<Vec<String>>),
    }

    #[derive(Default)]
    struct Link {
        bus: Option<zbus::Connection>,
        /// The last image. KWin may still be sending it after the time limit.
        reading: Option<tokio::task::AbortHandle>,
    }

    // Captures run on threads that come and go. The bus connection stays here.
    static WORKER: LazyLock<Option<mpsc::Sender<Request>>> = LazyLock::new(|| {
        let (requests, queue) = mpsc::channel::<Request>();
        std::thread::Builder::new()
            .name("kwin-capture".into())
            .spawn(move || {
                let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                else {
                    return;
                };
                let mut link = Link::default();
                while let Ok(request) = queue.recv() {
                    match request {
                        Request::Image(window, size, reply) => {
                            let answer = runtime.block_on(in_time(image(&mut link, window, size)));
                            finish(&mut link, answer, &reply);
                        }
                        Request::Effects(reply) => {
                            let answer = runtime.block_on(in_time(active(&mut link)));
                            finish(&mut link, answer, &reply);
                        }
                    }
                }
            })
            .ok()
            .map(|_| requests)
    });

    async fn in_time<T>(work: impl Future<Output = XResult<T>>) -> XResult<T> {
        tokio::time::timeout(LIMIT, work)
            .await
            .unwrap_or_else(|_| Err("KWin did not answer in time".into()))
    }

    fn finish<T>(link: &mut Link, answer: XResult<T>, reply: &Reply<T>) {
        if answer.is_err() {
            link.bus = None;
        }
        let _ = reply.send(answer.map_err(|e| e.to_string()));
    }

    async fn connect(bus: &mut Option<zbus::Connection>) -> XResult<&zbus::Connection> {
        Ok(match bus {
            Some(bus) => bus,
            None => bus.insert(zbus::Connection::session().await?),
        })
    }

    /// Keep one byte more than expected at most, which is enough to refuse the
    /// image, and read on to the end: KWin should not meet a closed pipe.
    pub(super) fn receive(mut from: impl io::Read, size: usize) -> io::Result<Vec<u8>> {
        let mut data = Vec::new();
        from.by_ref().take(size as u64 + 1).read_to_end(&mut data)?;
        io::copy(&mut from, &mut io::sink())?;
        Ok(data)
    }

    async fn active(link: &mut Link) -> XResult<Vec<String>> {
        let answer = connect(&mut link.bus)
            .await?
            .call_method(
                Some("org.kde.KWin"),
                "/Effects",
                Some("org.freedesktop.DBus.Properties"),
                "Get",
                &("org.kde.kwin.Effects", "activeEffects"),
            )
            .await?;
        let effects: OwnedVariant = answer.body().deserialize()?;
        Ok(Vec::try_from(effects)?)
    }

    async fn image(link: &mut Link, window: Window, size: usize) -> XResult<Image> {
        if link.reading.as_ref().is_some_and(|r| !r.is_finished()) {
            return Err("KWin is still sending the last window".into());
        }
        let bus = connect(&mut link.bus).await?;
        let (reader, writer) = io::pipe()?;
        // KWin writes while it answers, so somebody has to read meanwhile.
        let read = tokio::task::spawn_blocking(move || receive(reader, size));
        link.reading = Some(read.abort_handle());
        let answer = {
            let options = HashMap::from([
                ("include-decoration", Variant::from(true)),
                ("include-shadow", Variant::from(false)),
                ("include-cursor", Variant::from(false)),
                ("native-resolution", Variant::from(true)),
            ]);
            let body = (window.to_string(), options, Fd::from(writer.as_fd()));
            bus.call_method(
                Some("org.kde.KWin"),
                "/org/kde/KWin/ScreenShot2",
                Some("org.kde.KWin.ScreenShot2"),
                "CaptureWindow",
                &body,
            )
            .await
        };
        drop(writer);
        let answer = answer.inspect_err(|error| {
            if matches!(error, zbus::Error::MethodError(name, ..)
                if name.as_str().ends_with(".NoAuthorized"))
            {
                REFUSED.store(true, Ordering::Relaxed);
            }
        })?;
        let answer: HashMap<String, OwnedVariant> = answer.body().deserialize()?;
        let number = |key: &str| -> XResult<u32> {
            Ok(u32::try_from(
                answer.get(key).ok_or("incomplete KWin reply")?,
            )?)
        };
        let (width, height, stride) = (number("width")?, number("height")?, number("stride")?);
        let mut data = read.await??;
        let row = width.checked_mul(4);
        if width == 0 || row != Some(stride) || data.len() != stride as usize * height as usize {
            return Err("unexpected KWin image size".into());
        }
        premultiplied(number("format")?, &mut data)?;
        Ok((width, height, data))
    }

    fn ask<T>(request: impl FnOnce(Reply<T>) -> Request) -> XResult<T> {
        let (reply, answer) = mpsc::channel();
        let worker = WORKER.as_ref().ok_or("no thread for KWin")?;
        worker
            .send(request(reply))
            .map_err(|_| "no thread for KWin")?;
        Ok(answer.recv_timeout(LIMIT * 2)??)
    }

    pub fn window(window: Window, (width, height): (u32, u32)) -> XResult<Image> {
        let size = (width as usize)
            .checked_mul(height as usize)
            .and_then(|pixels| pixels.checked_mul(4))
            .filter(|&size| size <= IMAGE_LIMIT)
            .ok_or("window too large to rebuild")?;
        ask(|reply| Request::Image(window, size, reply))
    }

    pub fn effects() -> XResult<Vec<String>> {
        ask(Request::Effects)
    }
}

#[cfg(any(feature = "tray", feature = "wayland"))]
use service::effects;
#[cfg(any(feature = "tray", feature = "wayland"))]
pub(super) use service::window;

#[cfg(not(any(feature = "tray", feature = "wayland")))]
pub(super) fn window(_window: Window, _size: (u32, u32)) -> XResult<(u32, u32, Vec<u8>)> {
    Err("built without D-Bus".into())
}

#[cfg(not(any(feature = "tray", feature = "wayland")))]
fn effects() -> XResult<Vec<String>> {
    Err("built without D-Bus".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effects_that_move_or_cover_windows_are_refused() {
        let other = |names: &[&str]| {
            let names: Vec<_> = names.iter().map(|n| n.to_string()).collect();
            other_view(&names).cloned()
        };
        assert_eq!(other(&[]), None);
        assert_eq!(other(&["blur", "contrast", "slidingpopups"]), None);
        assert_eq!(other(&["blur", "overview"]).as_deref(), Some("overview"));
        assert_eq!(other(&["zoom"]).as_deref(), Some("zoom"));
        // An effect that nobody here has heard of is a doubt too.
        assert_eq!(other(&["wobbly"]).as_deref(), Some("wobbly"));
    }

    #[cfg(any(feature = "tray", feature = "wayland"))]
    #[test]
    fn a_window_image_is_read_to_the_end_but_not_kept_whole() {
        use std::io::Write as _;
        let send = |sent: usize| {
            let (reader, mut writer) = io::pipe().unwrap();
            // More than the pipe holds, so this ends only if somebody reads.
            let kwin = std::thread::spawn(move || writer.write_all(&vec![7; sent]));
            let kept = service::receive(reader, 100_000).unwrap().len();
            kwin.join().unwrap().unwrap();
            kept
        };
        assert_eq!(send(100_000), 100_000);
        assert_eq!(send(1_000_000), 100_001);
        assert_eq!(send(10), 10);
    }

    #[cfg(any(feature = "tray", feature = "wayland"))]
    #[test]
    fn a_huge_window_is_refused_before_asking_kwin() {
        for size in [(20_000, 20_000), (u32::MAX, u32::MAX)] {
            let error = window(1, size).unwrap_err().to_string();
            assert_eq!(error, "window too large to rebuild");
        }
    }

    #[test]
    fn every_kwin_format_ends_premultiplied() {
        let convert = |format| {
            let mut pixel = [200, 100, 0, 128];
            premultiplied(format, &mut pixel).map(|()| pixel)
        };
        assert_eq!(convert(4).unwrap(), [200, 100, 0, 255]);
        assert_eq!(convert(5).unwrap(), [100, 50, 0, 128]);
        assert_eq!(convert(6).unwrap(), [200, 100, 0, 128]);
        assert!(convert(7).is_err());
    }
}
