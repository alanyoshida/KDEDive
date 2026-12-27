//! Fetching model files.
use std::{io::Write as _, path::Path};

use futures::StreamExt as _;

use super::ModelError;

/// Download `url` into `target`, which appears only when complete.
pub(crate) async fn fetch(
    url: &str,
    target: &Path,
    progress: impl Fn(u8),
) -> Result<(), ModelError> {
    let failed = |_| ModelError::Transport("Model download failed".into());
    let io = |_| ModelError::Config("Could not write the model file".into());
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir).map_err(io)?;
    }
    let part = target.with_extension("part");
    let response = reqwest::get(url)
        .await
        .and_then(|r| r.error_for_status())
        .map_err(failed)?;
    let total = response.content_length().unwrap_or(0);
    let mut file = std::fs::File::create(&part).map_err(io)?;
    let mut done = 0;
    let mut body = response.bytes_stream();
    while let Some(chunk) = body.next().await {
        let chunk = chunk.map_err(failed)?;
        file.write_all(&chunk).map_err(io)?;
        done += chunk.len() as u64;
        if let Some(percent) = (done * 100).checked_div(total) {
            progress(percent.min(100) as u8);
        }
    }
    if total != 0 && done != total {
        return Err(ModelError::Transport("Model download was cut short".into()));
    }
    file.sync_all().map_err(io)?;
    std::fs::rename(&part, target).map_err(io)
}
