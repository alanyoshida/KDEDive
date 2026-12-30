//! One window with the frame KWin draws, through the same service Spectacle
//! uses. KDEDive declares it in its desktop entry; without that KWin refuses.

#[cfg(any(feature = "tray", feature = "wayland"))]
use std::time::Duration;

use super::*;

/// A frame or two for KWin. After this the HUD is hidden as before.
#[cfg(any(feature = "tray", feature = "wayland"))]
const LIMIT: Duration = Duration::from_millis(400);
static REFUSED: AtomicBool = AtomicBool::new(false);

/// False once KWin said that this program may not capture windows.
pub(super) fn available() -> bool {
    cfg!(any(feature = "tray", feature = "wayland")) && !REFUSED.load(Ordering::Relaxed)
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

    type Reply = Result<(u32, u32, Vec<u8>), String>;
    type Request = (Window, mpsc::Sender<Reply>);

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
                let mut bus = None;
                while let Ok((window, reply)) = queue.recv() {
                    let answer = runtime.block_on(async {
                        tokio::time::timeout(LIMIT, ask(&mut bus, window))
                            .await
                            .unwrap_or_else(|_| Err("KWin did not answer in time".into()))
                    });
                    if answer.is_err() {
                        bus = None;
                    }
                    let _ = reply.send(answer.map_err(|e| e.to_string()));
                }
            })
            .ok()
            .map(|_| requests)
    });

    async fn ask(
        bus: &mut Option<zbus::Connection>,
        window: Window,
    ) -> XResult<(u32, u32, Vec<u8>)> {
        let bus = match bus {
            Some(bus) => bus,
            None => bus.insert(zbus::Connection::session().await?),
        };
        let (mut reader, writer) = io::pipe()?;
        // KWin writes while it answers, so somebody has to read meanwhile.
        let read = tokio::task::spawn_blocking(move || {
            let mut data = Vec::new();
            reader.read_to_end(&mut data).map(|_| data)
        });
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
        if width == 0 || stride != width * 4 || data.len() != stride as usize * height as usize {
            return Err("unexpected KWin image size".into());
        }
        premultiplied(number("format")?, &mut data)?;
        Ok((width, height, data))
    }

    pub fn window(window: Window) -> XResult<(u32, u32, Vec<u8>)> {
        let (reply, answer) = mpsc::channel();
        WORKER
            .as_ref()
            .ok_or("no thread for KWin")?
            .send((window, reply))?;
        Ok(answer.recv_timeout(LIMIT * 2)??)
    }
}

#[cfg(any(feature = "tray", feature = "wayland"))]
pub(super) use service::window;

#[cfg(not(any(feature = "tray", feature = "wayland")))]
pub(super) fn window(_window: Window) -> XResult<(u32, u32, Vec<u8>)> {
    Err("built without D-Bus".into())
}

#[cfg(test)]
mod tests {
    use super::*;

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
