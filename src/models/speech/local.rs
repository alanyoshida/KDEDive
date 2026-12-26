//! Transcription inside the process with transcribe.cpp, and the models it can
//! use. A speech model written as `gguf:/path/model.gguf` runs here instead of
//! being sent to a server.
//!
//! One process has one recognizer, so the loaded model is global.
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

use crate::models::{ModelError, Pcm};

pub const PREFIX: &str = "gguf:";

/// A model offered for download.
pub struct Offer {
    pub id: &'static str,
    repo: &'static str,
    pub megabytes: u32,
}

/// Quantized builds published by the transcribe.cpp authors.
pub const OFFERS: [Offer; 5] = [
    offer("parakeet-ultra-Q8_0", "parakeet-ultra-gguf", 706),
    offer(
        "parakeet-tdt-0.6b-v3-Q8_0",
        "parakeet-tdt-0.6b-v3-gguf",
        705,
    ),
    offer(
        "whisper-large-v3-turbo-Q8_0",
        "whisper-large-v3-turbo-gguf",
        845,
    ),
    offer("whisper-medium-Q8_0", "whisper-medium-gguf", 793),
    offer("whisper-small-Q8_0", "whisper-small-gguf", 257),
];

const fn offer(id: &'static str, repo: &'static str, megabytes: u32) -> Offer {
    Offer {
        id,
        repo,
        megabytes,
    }
}

impl Offer {
    fn url(&self) -> String {
        format!(
            "https://huggingface.co/handy-computer/{}/resolve/main/{}.gguf",
            self.repo, self.id
        )
    }
}

struct State {
    selected: Option<PathBuf>,
    /// Model being fetched and how far it got, in percent.
    download: Option<(&'static str, u8)>,
    failed: Option<&'static str>,
}

static STATE: Mutex<State> = Mutex::new(State {
    selected: None,
    download: None,
    failed: None,
});

/// One row of the model list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub selected: bool,
    pub installed: bool,
    pub megabytes: u32,
    pub progress: Option<u8>,
    pub failed: bool,
}

fn home() -> Option<PathBuf> {
    std::env::home_dir()
}

/// Where downloads go.
fn models_dir(home: &Path) -> PathBuf {
    home.join(".local/share/kdedive/models")
}

/// Models on disk: ours, then the ones Handy already downloaded.
fn installed(home: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut scan = |dir: &Path| {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        found.extend(
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "gguf") && p.is_file()),
        );
    };
    scan(&models_dir(home));
    let hub = home.join(".cache/huggingface/hub");
    for repo in std::fs::read_dir(&hub).into_iter().flatten().flatten() {
        let name = repo.file_name();
        if !name
            .to_string_lossy()
            .starts_with("models--handy-computer--")
        {
            continue;
        }
        for snapshot in std::fs::read_dir(repo.path().join("snapshots"))
            .into_iter()
            .flatten()
            .flatten()
        {
            scan(&snapshot.path());
        }
    }
    found
}

fn id_of(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub fn selected() -> Option<PathBuf> {
    STATE.lock().unwrap().selected.clone()
}

/// The file behind an id, when it is on disk.
pub fn find(id: &str) -> Option<PathBuf> {
    installed(&home()?).into_iter().find(|p| id_of(p) == id)
}

/// Every known model. `None` unless recognition runs in this process.
pub fn entries() -> Option<Vec<Entry>> {
    let selected = selected()?;
    Some(entries_in(&home()?, &selected))
}

fn entries_in(home: &Path, selected: &Path) -> Vec<Entry> {
    let on_disk = installed(home);
    let (download, failed) = {
        let state = STATE.lock().unwrap();
        (state.download, state.failed)
    };
    let mut ids: Vec<String> = OFFERS.iter().map(|o| o.id.to_owned()).collect();
    for path in &on_disk {
        if !ids.contains(&id_of(path)) {
            ids.push(id_of(path));
        }
    }
    ids.into_iter()
        .map(|id| Entry {
            selected: id_of(selected) == id,
            installed: on_disk.iter().any(|p| id_of(p) == id),
            megabytes: OFFERS
                .iter()
                .find(|o| o.id == id)
                .map_or(0, |o| o.megabytes),
            progress: download.filter(|d| d.0 == id).map(|d| d.1),
            failed: failed.is_some_and(|f| f == id),
            id,
        })
        .collect()
}

/// Use `path` from the next utterance on, loading it now so that one is quick.
pub fn select(path: PathBuf) {
    STATE.lock().unwrap().selected = Some(path);
    #[cfg(feature = "local-stt")]
    if !cfg!(test) {
        let _ = std::thread::Builder::new()
            .name("speech-model".into())
            .spawn(|| {
                if engine::preload().is_err() {
                    tracing::warn!("speech_model_not_loaded");
                }
            });
    }
}

/// Fetch an offered model. Returns once it is on disk, or with the reason.
pub async fn download(id: &str) -> Result<PathBuf, ModelError> {
    let offer = OFFERS
        .iter()
        .find(|o| o.id == id)
        .ok_or_else(|| ModelError::Config("Unknown speech model".into()))?;
    {
        let mut state = STATE.lock().unwrap();
        if state.download.is_some() {
            return Err(ModelError::Config("Another model is downloading".into()));
        }
        state.download = Some((offer.id, 0));
        state.failed = None;
    }
    let result = fetch(offer).await;
    let mut state = STATE.lock().unwrap();
    state.download = None;
    if result.is_err() {
        state.failed = Some(offer.id);
    }
    result
}

async fn fetch(offer: &'static Offer) -> Result<PathBuf, ModelError> {
    use futures::StreamExt as _;
    use std::io::Write as _;

    let failed = |_| ModelError::Transport("Model download failed".into());
    let io = |_| ModelError::Config("Could not write the model file".into());
    let dir = models_dir(&home().ok_or_else(|| ModelError::Config("No home".into()))?);
    std::fs::create_dir_all(&dir).map_err(io)?;
    let target = dir.join(format!("{}.gguf", offer.id));
    let part = target.with_extension("part");
    let response = reqwest::get(offer.url())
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
            STATE.lock().unwrap().download = Some((offer.id, percent.min(100) as u8));
        }
    }
    if total != 0 && done != total {
        return Err(ModelError::Transport("Model download was cut short".into()));
    }
    file.sync_all().map_err(io)?;
    std::fs::rename(&part, &target).map_err(io)?;
    Ok(target)
}

/// Transcribe 16 kHz mono audio with the selected model.
pub(super) async fn transcribe(pcm: Pcm, language: Option<String>) -> Result<String, ModelError> {
    #[cfg(feature = "local-stt")]
    {
        tokio::task::spawn_blocking(move || engine::run(&pcm, language))
            .await
            .map_err(|_| ModelError::Protocol("Transcription worker stopped".into()))?
    }
    #[cfg(not(feature = "local-stt"))]
    {
        let _ = (pcm, language);
        Err(ModelError::Config(
            "This build has no local transcription (feature local-stt)".into(),
        ))
    }
}

#[cfg(feature = "local-stt")]
mod engine {
    use std::{path::PathBuf, sync::Mutex};

    use transcribe_cpp::{Model, RunOptions, Session};

    use crate::models::ModelError;

    static LOADED: Mutex<Option<(PathBuf, Session)>> = Mutex::new(None);

    fn with_session<T>(
        use_it: impl FnOnce(&mut Session) -> Result<T, ModelError>,
    ) -> Result<T, ModelError> {
        let path = super::selected()
            .ok_or_else(|| ModelError::Config("No speech model selected".into()))?;
        let mut loaded = LOADED.lock().unwrap();
        // Its progress messages would corrupt the terminal console.
        transcribe_cpp::disable_logging();
        if loaded.as_ref().is_none_or(|(p, _)| *p != path) {
            // Free the previous weights before loading the next ones.
            *loaded = None;
            let session = Model::load(&path)
                .and_then(|model| model.session())
                .map_err(|e| ModelError::Config(format!("Speech model: {e}")))?;
            *loaded = Some((path, session));
        }
        use_it(&mut loaded.as_mut().unwrap().1)
    }

    /// Load the model and run one second of silence: the first run on a GPU
    /// prepares its shaders, which the first utterance should not wait for.
    pub(super) fn preload() -> Result<(), ModelError> {
        with_session(|session| {
            let _ = session.run(&[0.; 16_000], &RunOptions::default());
            Ok(())
        })
    }

    pub(super) fn run(pcm: &[i16], language: Option<String>) -> Result<String, ModelError> {
        let audio: Vec<f32> = pcm.iter().map(|&s| f32::from(s) / 32_768.).collect();
        with_session(|session| {
            let hinted = RunOptions {
                language: language.clone(),
                ..Default::default()
            };
            session
                .run(&audio, &hinted)
                // Some models detect the language and refuse a hint.
                .or_else(|_| session.run(&audio, &RunOptions::default()))
                .map(|transcript| transcript.text.trim().to_owned())
                .map_err(|e| ModelError::Protocol(format!("Transcription: {e}")))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_offers_our_downloads_and_handy_models() {
        let home = std::env::temp_dir().join(format!("kdedive-models-{}", uuid::Uuid::new_v4()));
        let handy = home.join(".cache/huggingface/hub/models--handy-computer--x/snapshots/abc");
        std::fs::create_dir_all(&handy).unwrap();
        std::fs::create_dir_all(models_dir(&home)).unwrap();
        std::fs::write(handy.join("parakeet-ultra-Q8_0.gguf"), b"x").unwrap();
        std::fs::write(models_dir(&home).join("mine.gguf"), b"x").unwrap();
        std::fs::write(models_dir(&home).join("whisper-small-Q8_0.part"), b"x").unwrap();

        let list = entries_in(&home, &handy.join("parakeet-ultra-Q8_0.gguf"));
        let get = |id: &str| list.iter().find(|e| e.id == id).unwrap();
        assert!(get("parakeet-ultra-Q8_0").installed && get("parakeet-ultra-Q8_0").selected);
        assert!(get("mine").installed && !get("mine").selected);
        assert!(!get("whisper-small-Q8_0").installed, "a partial file");
        assert_eq!(list.len(), OFFERS.len() + 1);
        std::fs::remove_dir_all(home).unwrap();
    }

    /// KDEDIVE_STT_MODEL=model.gguf KDEDIVE_STT_WAV=16khz_mono.wav
    #[cfg(feature = "local-stt")]
    #[tokio::test]
    #[ignore = "needs a model file"]
    async fn transcribes_a_recording_with_a_real_model() {
        let wav = std::fs::read(std::env::var("KDEDIVE_STT_WAV").unwrap()).unwrap();
        let data = wav.windows(4).position(|w| w == b"data").unwrap() + 8;
        let pcm: Pcm = wav[data..]
            .chunks_exact(2)
            .map(|b| i16::from_le_bytes([b[0], b[1]]))
            .collect();
        STATE.lock().unwrap().selected = Some(std::env::var("KDEDIVE_STT_MODEL").unwrap().into());
        for _ in 0..3 {
            let start = std::time::Instant::now();
            let text = transcribe(pcm.clone(), Some("pt".into())).await.unwrap();
            println!("{} ms: {text}", start.elapsed().as_millis());
            assert!(text.to_lowercase().contains("calculadora"));
        }
    }
}
