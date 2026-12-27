//! `AGENTS.md`: the user's own guidance, added to the system prompt.
use std::{io::Write as _, path::Path};

pub const FILE: &str = "AGENTS.md";
const DEFAULT: &str = include_str!("default_agents.md");
/// Enough for real guidance, too little to crowd out the conversation.
const LIMIT: usize = 8 * 1024;

/// Put the starting text in place; an existing file is left alone.
pub fn install(dir: &Path) {
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dir.join(FILE));
    if let Ok(mut file) = file
        && file.write_all(DEFAULT.as_bytes()).is_err()
    {
        tracing::warn!("agents_file_not_written");
    }
}

/// Read on every request, so edits apply to the next one.
pub fn read(dir: &Path) -> Option<String> {
    let mut text = std::fs::read_to_string(dir.join(FILE)).ok()?;
    let mut end = text.len().min(LIMIT);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_starting_text_is_installed_once_and_the_users_edits_are_read() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read(dir.path()), None);
        install(dir.path());
        assert_eq!(read(dir.path()).as_deref(), Some(DEFAULT.trim()));
        std::fs::write(dir.path().join(FILE), "  use o Kate  \n").unwrap();
        install(dir.path());
        assert_eq!(read(dir.path()).as_deref(), Some("use o Kate"));
        std::fs::write(dir.path().join(FILE), "é".repeat(LIMIT)).unwrap();
        assert!(read(dir.path()).unwrap().len() <= LIMIT);
    }
}
