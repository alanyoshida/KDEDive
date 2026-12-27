//! Models that are still loading. The session waits for them before it opens
//! the microphone or takes a request.
use std::sync::{LazyLock, Mutex};

use tokio::sync::watch;

static PENDING: LazyLock<watch::Sender<usize>> = LazyLock::new(|| watch::Sender::new(0));

/// Loads run one at a time: two engines preparing the same GPU only compete.
static TURN: Mutex<()> = Mutex::new(());

struct Pending;

impl Drop for Pending {
    fn drop(&mut self) {
        PENDING.send_modify(|n| *n -= 1);
    }
}

/// Run `load` on its own thread, counted until it ends.
pub(crate) fn run(name: &str, load: impl FnOnce() + Send + 'static) {
    PENDING.send_modify(|n| *n += 1);
    let pending = Pending;
    // Without the thread the closure is dropped here, and the count with it.
    let _ = std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            let _pending = pending;
            let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
            load();
        });
}

pub fn busy() -> bool {
    *PENDING.borrow() > 0
}

/// Returns when nothing is loading.
pub async fn finished() {
    let _ = PENDING.subscribe().wait_for(|n| *n == 0).await;
}
