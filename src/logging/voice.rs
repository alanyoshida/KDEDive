//! Plain-text history of what was heard, for diagnosing recognition.
//!
//! It holds spoken words, so only the account can read it and one older file
//! is kept.
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::Path,
    time::SystemTime,
};

const LIMIT: u64 = 1024 * 1024;

/// Append one line. `kind` is what happened to `text`.
pub fn append(path: &Path, kind: &str, text: &str) -> io::Result<()> {
    if fs::metadata(path).is_ok_and(|file| file.len() >= LIMIT) {
        fs::rename(path, path.with_extension("log.1"))?;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)?;
    file.set_permissions(fs::Permissions::from_mode(0o600))?;
    let text: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let when = super::record::timestamp(SystemTime::now());
    writeln!(file, "{when} {kind}: {}", text.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_entry_is_one_private_line_and_old_history_rotates() {
        let dir = std::env::temp_dir().join(format!("kdedive-voice-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("voice.log");
        append(&path, "ouvido", "duas\nlinhas").unwrap();
        append(&path, "comando", "abra a calculadora").unwrap();
        let body = fs::read_to_string(&path).unwrap();
        assert_eq!(body.lines().count(), 2);
        assert!(body.contains("ouvido: duas linhas"), "{body}");
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        fs::write(&path, vec![b'x'; LIMIT as usize]).unwrap();
        append(&path, "ouvido", "novo").unwrap();
        assert!(dir.join("voice.log.1").exists());
        assert_eq!(fs::read_to_string(&path).unwrap().lines().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
}
