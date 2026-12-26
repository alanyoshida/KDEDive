//! A recording may start only after the native display commits a clear pill.
//! Never hide the window to achieve this: Stop stays live throughout.
use super::*;

mod local {
    use super::*;
    use crate::recording::{RecordingError, RecordingErrorCode};
    use std::sync::{Weak, atomic::AtomicUsize};

    type Display = (
        Weak<mpsc::Sender<Request>>,
        Option<Weak<dyn Fn() + Send + Sync>>,
    );
    static DISPLAYS: Mutex<Vec<Display>> = Mutex::new(Vec::new());
    static RECORDINGS: AtomicUsize = AtomicUsize::new(0);

    pub(in crate::overlay::native) fn register(display: Display) {
        let mut displays = DISPLAYS.lock().unwrap();
        displays.retain(|(tx, _)| tx.strong_count() != 0);
        displays.push(display);
    }

    pub(in crate::overlay::native) fn suppressed() -> bool {
        if super::ack::suppressed() {
            return true;
        }
        RECORDINGS.load(Ordering::Acquire) != 0
    }

    #[must_use]
    pub(crate) struct VoiceGuard(());

    impl Drop for VoiceGuard {
        fn drop(&mut self) {
            RECORDINGS.fetch_sub(1, Ordering::Release);
        }
    }

    impl VoiceGuard {
        pub(crate) fn acquire() -> Result<Self, RecordingError> {
            // Also cover HUDs that start while a headless recording is running.
            RECORDINGS.fetch_add(1, Ordering::AcqRel);
            let guard = Self(());
            let displays = DISPLAYS.lock().unwrap().clone();
            for (weak, wake) in displays {
                let Some(tx) = weak.upgrade() else { continue };
                let (done, ack) = mpsc::sync_channel(1);
                let refused = || {
                    RecordingError::new(
                        RecordingErrorCode::CleanUnsupported,
                        "Voice transcript suppression was not acknowledged",
                    )
                };
                tx.send((
                    Command::SuppressVoice,
                    Box::new(move |result| {
                        let _ = done.send(result);
                    }),
                ))
                .map_err(|_| refused())?;
                if let Some(wake) = wake.and_then(|w| w.upgrade()) {
                    wake();
                }
                ack.recv_timeout(Duration::from_millis(250))
                    .map_err(|_| refused())?
                    .map_err(|_| refused())?;
            }
            Ok(guard)
        }
    }
}

pub(crate) use local::VoiceGuard;

pub(super) use local::{register, suppressed};

#[cfg(test)]
pub(super) use crate::recording::linux::voice as mac_protocol;

pub(super) mod ack {

    use super::*;

    use crate::recording::linux::SuppressVoice;

    use std::{
        sync::OnceLock,
        task::{Context, Poll, Wake, Waker},
    };
    use tokio::sync::mpsc::Receiver;
    use tokio_util::sync::CancellationToken;

    // The recorder owns the sender for the process lifetime. Renew the waker
    // when a native HUD is recreated.
    static REQUESTS: OnceLock<Mutex<Receiver<SuppressVoice>>> = OnceLock::new();
    static LATCH: Mutex<Option<CancellationToken>> = Mutex::new(None);

    struct Notify(Arc<dyn Fn() + Send + Sync>);
    impl Wake for Notify {
        fn wake(self: Arc<Self>) {
            (self.0)();
        }
    }

    pub(in crate::overlay::native) fn register(
        wake: Arc<dyn Fn() + Send + Sync>,
        register_voice_display: impl FnOnce(tokio::sync::mpsc::Sender<SuppressVoice>) -> bool,
    ) -> Waker {
        REQUESTS.get_or_init(|| {
            let (tx, rx) = tokio::sync::mpsc::channel(1);
            register_voice_display(tx);
            Mutex::new(rx)
        });
        Waker::from(Arc::new(Notify(wake)))
    }

    pub(in crate::overlay::native) fn suppressed() -> bool {
        LATCH
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|t| !t.is_cancelled())
    }

    pub(in crate::overlay::native) fn poll<S: Surfaces>(hud: &mut Hud<S>, waker: &Waker) {
        let mut cx = Context::from_waker(waker);
        let mut rx = REQUESTS.get().unwrap().lock().unwrap();
        while let Poll::Ready(Some(request)) = rx.poll_recv(&mut cx) {
            if request.until_stop.is_cancelled() || suppressed() {
                continue;
            }
            *LATCH.lock().unwrap() = Some(request.until_stop.clone());
            if hud.clear_for_recording().is_ok() && !request.until_stop.is_cancelled() {
                let _ = request.displayed.try_send(());
            }
        }
    }
}

impl<S: Surfaces> Hud<S> {
    pub(super) fn clear_for_recording(&mut self) -> ResultOf<()> {
        self.accept_pending(self.context.generation_id);
        self.context.voice_line = None;
        self.expanding_since = None;
        // A previously failed upload may have left older pixels visible.
        self.redraw_chrome()?;
        if self.mapped && !self.chrome.compact {
            self.windows.confirm_pill_visible()?;
        }
        Ok(())
    }
}
