//! The models each configured provider offers for the Brain, for the panel.
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use crate::config::{AppConfig, CredentialsStore};

/// A list older than this is fetched again the next time it is read.
const STALE: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub provider: String,
    pub model: String,
    pub selected: bool,
}

struct Source {
    config: PathBuf,
    store: Arc<dyn CredentialsStore>,
}

#[derive(Default)]
struct State {
    source: Option<Arc<Source>>,
    entries: Vec<Entry>,
    fetched: Option<Instant>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn state<T>(with: impl FnOnce(&mut State) -> T) -> T {
    with(STATE.lock().unwrap().get_or_insert_with(State::default))
}

/// Where the providers and their credentials come from. Only the process that
/// can switch the model calls this; elsewhere there is no menu.
pub fn configure(config: PathBuf, store: Arc<dyn CredentialsStore>) {
    state(|s| s.source = Some(Arc::new(Source { config, store })));
}

/// The last list fetched, renewed in the background when it is old.
pub fn entries() -> Option<Vec<Entry>> {
    let (entries, stale) = state(|s| {
        s.source.as_ref()?;
        let stale = s.fetched.is_none_or(|at| at.elapsed() >= STALE);
        if stale {
            // Claimed now, so that only one fetch runs.
            s.fetched = Some(Instant::now());
        }
        Some((s.entries.clone(), stale))
    })?;
    if stale && let Ok(runtime) = tokio::runtime::Handle::try_current() {
        runtime.spawn(refresh());
    }
    (!entries.is_empty()).then_some(entries)
}

/// The provider and model in use, as the configuration file has them.
pub fn current(app: &AppConfig) -> (String, String) {
    let route = &app.routing.brain;
    let provider = route.provider().to_owned();
    let model = match route {
        crate::config::RoleRoute::WithModel { model, .. } => model.clone(),
        crate::config::RoleRoute::Named(_) => app
            .providers
            .get(&provider)
            .and_then(crate::config::effective_model_id)
            .unwrap_or_default()
            .to_owned(),
    };
    (provider, model)
}

/// Ask every provider that can hold a conversation which models it has.
pub async fn refresh() {
    let Some(source) = state(|s| s.source.clone()) else {
        return;
    };
    let Ok(app) = AppConfig::from_file(&source.config) else {
        return;
    };
    let mut providers: Vec<_> = app.providers.iter().collect();
    providers.sort_by(|a, b| a.0.cmp(b.0));
    let lists = futures::future::join_all(providers.into_iter().filter_map(|(name, provider)| {
        let adapter = provider.profile().adapter;
        // Speech providers have no conversation to offer.
        if ["transcribe", "tts", "speech", "disabled"]
            .iter()
            .any(|kind| adapter.contains(kind))
            || name == app.routing.speech.provider()
        {
            return None;
        }
        let store = source.store.clone();
        Some(async move {
            let models = crate::diagnostics::list_models(provider, store.as_ref()).await;
            (name.clone(), models)
        })
    }))
    .await;
    let selected = current(&app);
    let entries = assemble(lists, &selected);
    state(|s| {
        s.entries = entries;
        s.fetched = Some(Instant::now());
    });
}

/// Keep the models that can answer, and always show the one in use.
fn assemble(lists: Vec<(String, Vec<String>)>, selected: &(String, String)) -> Vec<Entry> {
    let mut entries = Vec::new();
    for (provider, mut models) in lists {
        models.retain(|model| {
            let model = model.to_ascii_lowercase();
            !["embed", "whisper", "transcribe", "tts", "rerank", "dall-e"]
                .iter()
                .any(|kind| model.contains(kind))
        });
        if provider == selected.0 && !selected.1.is_empty() && !models.contains(&selected.1) {
            models.insert(0, selected.1.clone());
        }
        models.dedup();
        entries.extend(models.into_iter().map(|model| Entry {
            selected: provider == selected.0 && model == selected.1,
            provider: provider.clone(),
            model,
        }));
    }
    entries
}

/// Mark the new choice before the next fetch.
pub fn select(provider: &str, model: &str) {
    state(|s| {
        for entry in &mut s.entries {
            entry.selected = entry.provider == provider && entry.model == model;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_keep_conversation_models_and_the_one_in_use() {
        let lists = vec![(
            "local".to_owned(),
            vec!["qwen".to_owned(), "text-embedding-nomic".to_owned()],
        )];
        let entries = assemble(lists, &("local".into(), "gemma".into()));
        let shown: Vec<_> = entries
            .iter()
            .map(|e| (e.model.as_str(), e.selected))
            .collect();
        assert_eq!(shown, [("gemma", true), ("qwen", false)]);
    }
}
