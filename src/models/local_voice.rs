//! Spoken replies inside the process with kokoro.cpp. A voice model written as
//! `gguf:/path/model.gguf` runs here instead of being asked from a server.
//!
//! One process has one voice, so the loaded model is global.
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

use futures::future::BoxFuture;

use super::{ModelError, Pcm, PlaybackKey, VoiceOutput};
use crate::audio::AudioBackend;

pub const PREFIX: &str = "gguf:";

const REPOSITORY: &str = "https://huggingface.co/simonfxr/kokoro.cpp-GGUF/resolve/main";

/// A file offered for download: a model, or a voice.
struct Offer {
    id: &'static str,
    megabytes: u32,
    voice: bool,
}

const OFFERS: [Offer; 7] = [
    model("kokoro-82m-q8_0", 135),
    model("kokoro-82m-f16", 156),
    voice("pf_dora"),
    voice("pm_alex"),
    voice("pm_santa"),
    voice("af_heart"),
    voice("ef_dora"),
];

const fn model(id: &'static str, megabytes: u32) -> Offer {
    Offer {
        id,
        megabytes,
        voice: false,
    }
}

const fn voice(id: &'static str) -> Offer {
    Offer {
        id,
        megabytes: 1,
        voice: true,
    }
}

fn file_name(id: &str, voice: bool) -> String {
    if voice {
        format!("kokoro-voice-{id}.gguf")
    } else {
        format!("{id}.gguf")
    }
}

/// The eSpeak language of a voice, which its first letter names.
fn language(voice: &str) -> &'static str {
    match voice.chars().next() {
        Some('p') => "pt-br",
        Some('e') => "es",
        Some('f') => "fr-fr",
        Some('h') => "hi",
        Some('i') => "it",
        Some('j') => "ja",
        Some('z') => "cmn",
        Some('b') => "en-gb",
        _ => "en-us",
    }
}

struct State {
    selected: Option<(PathBuf, String)>,
    download: Option<(&'static str, u8)>,
    failed: Option<&'static str>,
}

static STATE: Mutex<State> = Mutex::new(State {
    selected: None,
    download: None,
    failed: None,
});

/// One row of the voice list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub voice: bool,
    pub selected: bool,
    pub installed: bool,
    pub megabytes: u32,
    pub progress: Option<u8>,
    pub failed: bool,
}

fn voices_dir(home: &Path) -> PathBuf {
    home.join(".local/share/kdedive/voices")
}

pub fn selected() -> Option<(PathBuf, String)> {
    STATE.lock().unwrap().selected.clone()
}

/// Every known model and voice. `None` unless replies are spoken here.
pub fn entries() -> Option<Vec<Entry>> {
    let selected = selected()?;
    Some(entries_in(&std::env::home_dir()?, &selected))
}

fn entries_in(home: &Path, (model, voice): &(PathBuf, String)) -> Vec<Entry> {
    let (download, failed) = {
        let state = STATE.lock().unwrap();
        (state.download, state.failed)
    };
    let dir = voices_dir(home);
    OFFERS
        .iter()
        .map(|offer| {
            let name = file_name(offer.id, offer.voice);
            // Files may also sit next to the configured model.
            let beside = model.with_file_name(&name);
            Entry {
                id: offer.id.into(),
                voice: offer.voice,
                selected: if offer.voice {
                    voice == offer.id
                } else {
                    model.file_name().is_some_and(|f| *f == *name)
                },
                installed: dir.join(&name).is_file() || beside.is_file(),
                megabytes: offer.megabytes,
                progress: download.filter(|d| d.0 == offer.id).map(|d| d.1),
                failed: failed.is_some_and(|f| f == offer.id),
            }
        })
        .collect()
}

/// The file of a voice: next to the model, or among the downloads.
fn voice_file(model: &Path, voice: &str) -> Option<PathBuf> {
    let name = file_name(voice, true);
    [
        Some(model.with_file_name(&name)),
        std::env::home_dir().map(|home| voices_dir(&home).join(&name)),
    ]
    .into_iter()
    .flatten()
    .find(|p| p.is_file())
}

/// Speak with these from the next reply on, loading them now.
pub fn select(model: PathBuf, voice: String) {
    STATE.lock().unwrap().selected = Some((model, voice));
    #[cfg(feature = "local-tts")]
    if !cfg!(test) {
        super::loading::run("voice-model", || {
            // The first run on a GPU prepares its shaders.
            if engine::speak("Ok.").is_err() {
                tracing::warn!("voice_model_not_loaded");
            }
        });
    }
}

/// Choose an offered model or voice, fetching it first when needed. Returns
/// the new pair, which the caller persists.
pub async fn choose(
    id: &str,
    progress: impl Fn() + Send + Sync,
) -> Result<(PathBuf, String), ModelError> {
    let offer = OFFERS
        .iter()
        .find(|o| o.id == id)
        .ok_or_else(|| ModelError::Config("Unknown voice".into()))?;
    let (mut model, mut voice) =
        selected().ok_or_else(|| ModelError::Config("Local voice is not configured".into()))?;
    let home = std::env::home_dir().ok_or_else(|| ModelError::Config("No home".into()))?;
    let name = file_name(offer.id, offer.voice);
    let found = [model.with_file_name(&name), voices_dir(&home).join(&name)]
        .into_iter()
        .find(|p| p.is_file());
    let file = match found {
        Some(file) => file,
        None => {
            {
                let mut state = STATE.lock().unwrap();
                if state.download.is_some() {
                    return Err(ModelError::Config("Another voice is downloading".into()));
                }
                state.download = Some((offer.id, 0));
                state.failed = None;
            }
            let folder = if offer.voice { "voices/" } else { "" };
            let target = voices_dir(&home).join(&name);
            let result = super::download::fetch(
                &format!("{REPOSITORY}/{folder}{name}"),
                &target,
                |percent| {
                    STATE.lock().unwrap().download = Some((offer.id, percent));
                    progress();
                },
            )
            .await;
            let mut state = STATE.lock().unwrap();
            state.download = None;
            if result.is_err() {
                state.failed = Some(offer.id);
            }
            result?;
            target
        }
    };
    if offer.voice {
        voice = offer.id.into();
    } else {
        model = file;
    }
    select(model.clone(), voice.clone());
    Ok((model, voice))
}

/// Text in pieces short enough for one run of the model, ending where a pause
/// sounds natural.
fn pieces(text: &str) -> Vec<String> {
    const LIMIT: usize = 240;
    let mut out = Vec::new();
    let mut piece = String::new();
    for word in text.split_whitespace() {
        if !piece.is_empty() && piece.chars().count() + word.chars().count() >= LIMIT {
            out.push(std::mem::take(&mut piece));
        }
        if !piece.is_empty() {
            piece.push(' ');
        }
        piece.push_str(word);
        // A full stop ends the piece; a comma does once it is long enough.
        let ends = word.ends_with(['.', '!', '?'])
            || (word.ends_with([',', ';', ':']) && piece.chars().count() > LIMIT / 2);
        if ends {
            out.push(std::mem::take(&mut piece));
        }
    }
    if !piece.is_empty() {
        out.push(piece);
    }
    out
}

/// The voice behind the `VoiceOutput` seam.
pub(super) struct LocalVoice;

impl LocalVoice {
    async fn piece(text: String) -> Result<Pcm, ModelError> {
        #[cfg(feature = "local-tts")]
        {
            tokio::task::spawn_blocking(move || engine::speak(&text))
                .await
                .map_err(|_| ModelError::Protocol("Voice worker stopped".into()))?
        }
        #[cfg(not(feature = "local-tts"))]
        {
            let _ = text;
            Err(ModelError::Config(
                "This build has no local voice (feature local-tts)".into(),
            ))
        }
    }
}

impl VoiceOutput for LocalVoice {
    fn synthesize<'a>(&'a self, text: &'a str) -> BoxFuture<'a, Result<Pcm, ModelError>> {
        Box::pin(async move {
            let mut pcm = Vec::new();
            for piece in pieces(text) {
                pcm.extend(Self::piece(piece).await?);
            }
            Ok(pcm)
        })
    }

    /// Each piece plays while the next is made; dropping the future stops
    /// between pieces.
    fn play_stream<'a>(
        &'a self,
        text: &'a str,
        audio: &'a dyn AudioBackend,
        key: PlaybackKey,
    ) -> BoxFuture<'a, Result<usize, ModelError>> {
        Box::pin(async move {
            let mut total = 0;
            for piece in pieces(text) {
                let pcm = Self::piece(piece).await?;
                total += pcm.len();
                super::voice_output::play(audio, key, &pcm).await?;
            }
            Ok(total)
        })
    }
}

#[cfg(feature = "local-tts")]
mod engine {
    use std::{
        ffi::{CString, c_char, c_int, c_void},
        os::unix::ffi::OsStrExt as _,
        path::{Path, PathBuf},
        sync::{Mutex, OnceLock},
    };

    use super::{ModelError, Pcm};

    /// `struct kokoro_context_params` of kokoro.h, ABI version checked by the library.
    #[repr(C)]
    struct Params {
        abi_version: c_int,
        n_threads: c_int,
        verbosity: c_int,
        length_scale: f32,
        espeak_lang: [c_char; 32],
        backend: c_int,
        device: c_int,
    }

    struct Api {
        default_params: unsafe extern "C" fn() -> Params,
        init: unsafe extern "C" fn(*const c_char, Params) -> *mut c_void,
        free: unsafe extern "C" fn(*mut c_void),
        load_voice: unsafe extern "C" fn(*mut c_void, *const c_char) -> c_int,
        set_language: unsafe extern "C" fn(*mut c_void, *const c_char) -> c_int,
        synthesize: unsafe extern "C" fn(*mut c_void, *const c_char, *mut c_int) -> *mut f32,
        free_pcm: unsafe extern "C" fn(*mut f32),
    }

    /// Where the library may be: installed beside the program, or as built.
    fn candidates() -> Vec<PathBuf> {
        let mut found = Vec::new();
        if let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
        {
            found.push(dir.join("../lib/kdedive/libkokoro.so"));
            found.push(dir.join("libkokoro.so"));
        }
        found.extend(option_env!("KDEDIVE_KOKORO_BUILT").map(PathBuf::from));
        found
    }

    fn api() -> Result<&'static Api, ModelError> {
        static API: OnceLock<Option<Api>> = OnceLock::new();
        API.get_or_init(|| {
            let path = candidates().into_iter().find(|p| p.is_file())?;
            let path = CString::new(path.as_os_str().as_bytes()).ok()?;
            // RTLD_LOCAL keeps the library's own ggml to itself. The handle is
            // never closed.
            let handle = unsafe { libc::dlopen(path.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
            if handle.is_null() {
                return None;
            }
            macro_rules! symbol {
                ($name:literal) => {{
                    let address = unsafe { libc::dlsym(handle, $name.as_ptr()) };
                    if address.is_null() {
                        return None;
                    }
                    // The signature is the one kokoro.h declares.
                    unsafe { std::mem::transmute::<*mut c_void, _>(address) }
                }};
            }
            Some(Api {
                default_params: symbol!(c"kokoro_context_default_params"),
                init: symbol!(c"kokoro_init_from_file"),
                free: symbol!(c"kokoro_free"),
                load_voice: symbol!(c"kokoro_load_voice_pack"),
                set_language: symbol!(c"kokoro_set_language"),
                synthesize: symbol!(c"kokoro_synthesize"),
                free_pcm: symbol!(c"kokoro_pcm_free"),
            })
        })
        .as_ref()
        .ok_or_else(|| ModelError::Config("The voice library libkokoro.so is missing".into()))
    }

    struct Loaded {
        context: *mut c_void,
        model: PathBuf,
        voice: String,
    }

    // The context is only used while holding the lock.
    unsafe impl Send for Loaded {}

    impl Drop for Loaded {
        fn drop(&mut self) {
            if let Ok(api) = api() {
                unsafe { (api.free)(self.context) };
            }
        }
    }

    static LOADED: Mutex<Option<Loaded>> = Mutex::new(None);

    fn path_text(path: &Path) -> Result<CString, ModelError> {
        CString::new(path.as_os_str().as_bytes())
            .map_err(|_| ModelError::Config("Invalid voice model path".into()))
    }

    fn load(api: &Api, model: &Path, voice: &str) -> Result<Loaded, ModelError> {
        if !model.is_file() {
            return Err(ModelError::Config("The voice model file is missing".into()));
        }
        let mut params = unsafe { (api.default_params)() };
        params.verbosity = 0;
        params.n_threads =
            std::thread::available_parallelism().map_or(4, |n| n.get().min(8) as c_int);
        let context = unsafe { (api.init)(path_text(model)?.as_ptr(), params) };
        if context.is_null() {
            return Err(ModelError::Config("Could not load the voice model".into()));
        }
        // Freed by Drop from here on.
        let mut loaded = Loaded {
            context,
            model: model.to_owned(),
            voice: String::new(),
        };
        change_voice(api, &mut loaded, voice)?;
        Ok(loaded)
    }

    fn change_voice(api: &Api, loaded: &mut Loaded, voice: &str) -> Result<(), ModelError> {
        let file = super::voice_file(&loaded.model, voice)
            .ok_or_else(|| ModelError::Config("The voice file is missing".into()))?;
        let language = CString::new(super::language(voice)).unwrap_or_default();
        let ok = unsafe {
            (api.load_voice)(loaded.context, path_text(&file)?.as_ptr()) == 0
                && (api.set_language)(loaded.context, language.as_ptr()) == 0
        };
        if !ok {
            return Err(ModelError::Config("Could not load the voice".into()));
        }
        loaded.voice = voice.into();
        Ok(())
    }

    /// 24 kHz mono samples of one short piece of text.
    pub(super) fn speak(text: &str) -> Result<Pcm, ModelError> {
        let api = api()?;
        let (model, voice) =
            super::selected().ok_or_else(|| ModelError::Config("No voice selected".into()))?;
        let mut slot = LOADED.lock().unwrap();
        if slot.as_ref().is_none_or(|l| l.model != model) {
            // Free the previous weights before loading the next ones.
            *slot = None;
            *slot = Some(load(api, &model, &voice)?);
        }
        let loaded = slot.as_mut().unwrap();
        if loaded.voice != voice {
            change_voice(api, loaded, &voice)?;
        }
        let text = CString::new(text.replace('\0', " "))
            .map_err(|_| ModelError::Protocol("Invalid text".into()))?;
        let mut count = 0;
        let samples = unsafe { (api.synthesize)(loaded.context, text.as_ptr(), &mut count) };
        if samples.is_null() {
            // Text without anything to pronounce, such as a lone symbol.
            return Ok(Pcm::new());
        }
        let pcm = unsafe { std::slice::from_raw_parts(samples, count.max(0) as usize) }
            .iter()
            .map(|s| (s.clamp(-1., 1.) * 32_767.) as i16)
            .collect();
        unsafe { (api.free_pcm)(samples) };
        Ok(pcm)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_is_cut_where_it_pauses() {
        assert_eq!(pieces("Um. Dois! Três"), ["Um.", "Dois!", "Três"]);
        let long = "palavra ".repeat(100);
        let cut = pieces(&long);
        assert!(cut.len() > 1 && cut.iter().all(|p| p.chars().count() < 250));
        assert_eq!(cut.join(" "), long.trim_end());
    }

    #[test]
    fn lists_offers_and_marks_the_selection() {
        let home = std::env::temp_dir().join(format!("kdedive-voices-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(voices_dir(&home)).unwrap();
        std::fs::write(voices_dir(&home).join("kokoro-voice-pf_dora.gguf"), b"x").unwrap();
        let list = entries_in(
            &home,
            &(home.join("kokoro-82m-q8_0.gguf"), "pf_dora".into()),
        );
        let get = |id: &str| list.iter().find(|e| e.id == id).unwrap();
        assert!(get("pf_dora").selected && get("pf_dora").installed);
        assert!(get("kokoro-82m-q8_0").selected && !get("kokoro-82m-q8_0").installed);
        assert!(!get("pm_alex").installed);
        assert_eq!(
            (language("pm_alex"), language("af_heart")),
            ("pt-br", "en-us")
        );
        std::fs::remove_dir_all(home).unwrap();
    }

    /// KDEDIVE_TTS_MODEL=model.gguf, with kokoro-voice-pf_dora.gguf beside it.
    #[cfg(feature = "local-tts")]
    #[tokio::test]
    #[ignore = "needs voice files"]
    async fn speaks_a_sentence_with_a_real_model() {
        let model = PathBuf::from(std::env::var("KDEDIVE_TTS_MODEL").unwrap());
        STATE.lock().unwrap().selected = Some((model, "pf_dora".into()));
        for _ in 0..2 {
            let start = std::time::Instant::now();
            let pcm = LocalVoice
                .synthesize("Claro! Posso abrir a calculadora agora.")
                .await
                .unwrap();
            println!(
                "{} ms for {} samples",
                start.elapsed().as_millis(),
                pcm.len()
            );
            assert!(pcm.len() > 24_000);
        }
    }
}
