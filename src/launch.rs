//! What the launcher does when the background app cannot start: the menu icon
//! has no terminal, so it says so on the desktop.
use std::process::{Command, ExitStatus, Stdio};

use kdedive::i18n::{I18nCatalog, Locale, MsgKey};

/// Attempts when the app dies while starting. A graphics driver that fails to
/// hand over the card takes the process down, and usually works the next time.
pub const ATTEMPTS: u32 = 3;

/// The child was killed by a signal before it was ready.
#[derive(Debug)]
pub struct Crashed(pub ExitStatus);

impl std::fmt::Display for Crashed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "daemon crashed while starting ({})", self.0)
    }
}

impl std::error::Error for Crashed {}

/// Whether this death is worth another try: an abort or a memory fault, not
/// someone stopping the process.
pub fn crashed(status: ExitStatus) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        matches!(
            status.signal(),
            Some(libc::SIGABRT | libc::SIGSEGV | libc::SIGBUS | libc::SIGILL | libc::SIGFPE)
        )
    }
    #[cfg(not(unix))]
    {
        let _ = status;
        false
    }
}

/// A Wayland login, where KDEDive cannot see or drive the desktop.
pub fn wayland_session(session_type: Option<&str>, wayland_display: Option<&str>) -> bool {
    session_type.is_some_and(|s| s.eq_ignore_ascii_case("wayland"))
        && wayland_display.is_some_and(|d| !d.is_empty())
}

/// Show an error window, without waiting for it to be closed.
pub fn tell(locale: Locale, key: MsgKey) {
    let text = I18nCatalog::new(locale).text(key);
    let shown = |program: &str, args: &[&str]| {
        Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
    };
    if !shown("kdialog", &["--title", "KDEDive", "--error", text]) {
        shown("notify-send", &["--urgency=critical", "KDEDive", text]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_wayland_login_is_turned_away() {
        assert!(wayland_session(Some("wayland"), Some("wayland-0")));
        assert!(!wayland_session(Some("x11"), None));
        assert!(!wayland_session(Some("wayland"), None));
        assert!(!wayland_session(None, Some("wayland-0")));
    }

    #[cfg(unix)]
    #[test]
    fn an_abort_is_retried_and_an_ordinary_exit_is_not() {
        use std::os::unix::process::ExitStatusExt;
        assert!(crashed(ExitStatus::from_raw(libc::SIGABRT)));
        assert!(!crashed(ExitStatus::from_raw(libc::SIGTERM)));
        assert!(!crashed(ExitStatus::from_raw(1 << 8)));
    }
}
