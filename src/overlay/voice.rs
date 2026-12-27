//! Display-only input from the speech classifier. No serialization or history.
use super::Instant;
use crate::i18n::{I18nCatalog, Locale, MsgKey};
use std::time::Duration;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoicePhase {
    Draft,
    Final,
    Ignored,
}

/// Where the final reply stands. `Text` means it is not spoken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplyStage {
    Preparing,
    Speaking,
    Text,
    /// The command that was understood, before any reply.
    Heard,
    /// The session is waiting for its models.
    Loading,
}

/// Longest reply kept for the panel, in graphemes.
const REPLY_LIMIT: usize = 8_000;

#[derive(Clone, PartialEq, Eq)]
enum VoiceText {
    Command(String),
    Listening,
    Reason(MsgKey),
    Reply {
        stage: ReplyStage,
        body: std::sync::Arc<str>,
    },
}

#[derive(Clone, PartialEq, Eq)]
pub struct VoiceLine {
    pub generation: u64,
    pub revision: u64,
    pub phase: VoicePhase,
    text: VoiceText,
    pub expires_at: Instant,
}

impl std::fmt::Debug for VoiceLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VoiceLine")
            .field("generation", &self.generation)
            .field("revision", &self.revision)
            .field("phase", &self.phase)
            .finish_non_exhaustive()
    }
}

impl VoiceLine {
    /// Only the opt-in speech producer can classify an eligible command.
    /// Pass None while the utterance might still be literal dictation.
    pub fn draft(generation: u64, revision: u64, command: Option<&str>) -> Self {
        let text = command.map_or(VoiceText::Listening, bounded_command);
        Self::new(generation, revision, VoicePhase::Draft, text)
    }

    pub fn final_command(generation: u64, revision: u64, command: &str) -> Self {
        Self::new(
            generation,
            revision,
            VoicePhase::Final,
            bounded_command(command),
        )
    }

    pub fn ignored(generation: u64, revision: u64, reason: MsgKey) -> Self {
        Self::new(
            generation,
            revision,
            VoicePhase::Ignored,
            VoiceText::Reason(reason),
        )
    }

    /// The committed final reply, shown under the panel. Memory only.
    pub fn reply(
        generation: u64,
        revision: u64,
        stage: ReplyStage,
        reply: &str,
        lasts: Duration,
    ) -> Self {
        let text = VoiceText::Reply {
            stage,
            body: panel_text(reply).into(),
        };
        let mut line = Self::new(generation, revision, VoicePhase::Final, text);
        line.expires_at = Instant::now() + lasts;
        line
    }

    fn new(generation: u64, revision: u64, phase: VoicePhase, text: VoiceText) -> Self {
        Self {
            generation,
            revision,
            phase,
            text,
            expires_at: Instant::now() + Duration::from_secs(2),
        }
    }

    pub fn label(&self, locale: Locale) -> Option<&str> {
        match &self.text {
            VoiceText::Listening => None,
            VoiceText::Command(s) => Some(s),
            VoiceText::Reply { stage, .. } => Some(match (locale, *stage) {
                (Locale::PtBr, ReplyStage::Preparing) => "⏳ Gerando áudio…",
                (Locale::PtBr, ReplyStage::Speaking) => "🔊 Falando…",
                (Locale::PtBr, ReplyStage::Text) => "Resposta",
                (Locale::PtBr, ReplyStage::Heard) => "🎤 Você disse",
                (Locale::PtBr, ReplyStage::Loading) => "⏳ Carregando modelos…",
                (_, ReplyStage::Preparing) => "⏳ Preparing audio…",
                (_, ReplyStage::Speaking) => "🔊 Speaking…",
                (_, ReplyStage::Text) => "Reply",
                (_, ReplyStage::Heard) => "🎤 You said",
                (_, ReplyStage::Loading) => "⏳ Loading models…",
            }),
            VoiceText::Reason(key) => {
                let reason = I18nCatalog::new(locale).text(*key);
                Some(
                    &reason[..reason
                        .grapheme_indices(true)
                        .nth(96)
                        .map_or(reason.len(), |(i, _)| i)],
                )
            }
        }
    }
}

/// The reply as it should be heard and read: no markdown marks, controls or
/// direction overrides. Line breaks stay.
pub(crate) fn plain_text(reply: &str) -> String {
    let mut lines = Vec::new();
    for line in reply.lines() {
        let mut line: String = line
            .chars()
            .filter(|&c| {
                !(c.is_control()
                    || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
            })
            .collect();
        line = line.trim().to_owned();
        // Code fences and table rules carry nothing to say.
        if line.starts_with("```")
            || (line.contains('-') && line.chars().all(|c| "|-: ".contains(c)))
        {
            continue;
        }
        line = line.trim_start_matches(['#', '>']).trim_start().to_owned();
        for bullet in ["- ", "* ", "+ "] {
            if let Some(rest) = line.strip_prefix(bullet) {
                line = rest.to_owned();
                break;
            }
        }
        if line.len() > 1 && line.starts_with('|') && line.ends_with('|') {
            line = line
                .trim_matches('|')
                .split('|')
                .map(str::trim)
                .collect::<Vec<_>>()
                .join(", ");
        }
        // [label](target) keeps only the label.
        while let Some(middle) = line.find("](") {
            let Some(open) = line[..middle].rfind('[') else {
                break;
            };
            let Some(close) = line[middle..].find(')') else {
                break;
            };
            let label = line[open + 1..middle].to_owned();
            line.replace_range(open..=middle + close, &label);
        }
        // A spaced asterisk is a product. Any other one is emphasis.
        line = line
            .replace(" * ", " × ")
            .replace(['*', '`'], "")
            .replace("__", "");
        lines.push(line);
    }
    lines.join("\n").trim().to_owned()
}

fn panel_text(reply: &str) -> String {
    let clean = plain_text(reply);
    match clean.grapheme_indices(true).nth(REPLY_LIMIT) {
        Some((end, _)) => format!("{}…", &clean[..end]),
        None => clean,
    }
}

impl VoiceLine {
    /// An answer (or the command understood). It stays on screen while the
    /// microphone is muted or the session is paused.
    pub(super) fn is_reply(&self) -> bool {
        matches!(self.text, VoiceText::Reply { .. })
    }

    pub fn body(&self) -> Option<&str> {
        match &self.text {
            VoiceText::Reply { body, .. } => Some(body).filter(|b| !b.is_empty()).map(|b| &**b),
            _ => None,
        }
    }
}

fn bounded_command(command: &str) -> VoiceText {
    let mut line = String::new();
    let mut space = false;
    let start = command
        .grapheme_indices(true)
        .nth_back(95)
        .map_or(0, |(i, _)| i);
    for c in command[start..].chars() {
        if c.is_control()
            || c.is_whitespace()
            || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        {
            space = !line.is_empty();
        } else {
            if space {
                line.push(' ');
                space = false;
            }
            line.push(c);
        }
    }
    if line.is_empty() {
        VoiceText::Listening
    } else {
        VoiceText::Command(line)
    }
}

#[cfg(test)]
mod tests {
    use super::plain_text;

    #[test]
    fn markdown_marks_are_not_read_aloud() {
        let reply = "## Resumo\n\n**6 * 7 = 42**, veja `nome_do_arquivo`.\n\n- um *item*\n* outro\n> nota [aqui](https://exemplo.test/a)\n\n| A | B |\n|---|---|\n| 1 | 2 |\n```sh\nls -l\n```";
        assert_eq!(
            plain_text(reply),
            "Resumo\n\n6 × 7 = 42, veja nome_do_arquivo.\n\num item\noutro\nnota aqui\n\nA, B\n1, 2\nls -l"
        );
    }
}
