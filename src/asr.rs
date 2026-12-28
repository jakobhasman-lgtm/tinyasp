//! Speech to text with the TinyASR models that are built into the program.

use crate::lang::Lang;
use std::{io::Read, time::Instant};
use tinyasr::{Event, Files, Models, Options, Session, Word};

static EN_RU_UK: &[u8] = include_bytes!("../vendor/tinyasr/models/en-ru-uk.tzf.gz");
static TG: &[u8] = include_bytes!("../vendor/tinyasr/models/tg.tzf.gz");
static VAD: &[u8] = include_bytes!("../vendor/tinyasr/models/silero_vad.onnx.gz");
static PARAGRAPHS: &[u8] = include_bytes!("../vendor/tinyasr/models/tinypar.tpar.gz");

/// Which model file a language is in, so that languages sharing one load it once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModelId {
    EnRuUk,
    Tg,
}

impl From<Lang> for ModelId {
    fn from(lang: Lang) -> ModelId {
        match lang {
            Lang::Ru | Lang::En => ModelId::EnRuUk,
            Lang::Tg => ModelId::Tg,
        }
    }
}

fn unzip(gz: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(gz).read_to_end(&mut out).map_err(|e| e.to_string())?;
    Ok(out)
}

pub struct Recognizer(Models);

impl Recognizer {
    pub fn load(id: ModelId) -> Result<Recognizer, String> {
        let asr = unzip(match id {
            ModelId::EnRuUk => EN_RU_UK,
            ModelId::Tg => TG,
        })?;
        let mut models = Models::load(Files { asr: &asr, vad: &unzip(VAD)? })?;
        models.set_para(Some(&unzip(PARAGRAPHS)?))?;
        models.set_threads(std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 4)));
        Ok(Recognizer(models))
    }

    pub fn start(&self, lang: Lang) -> Result<Dictation<'_>, String> {
        let t0 = Instant::now();
        let options = Options { clock: Some(Box::new(move || t0.elapsed().as_secs_f64())), ..Default::default() };
        Ok(Dictation { session: Session::new(&self.0, lang.code(), options)?, fixed: Vec::new(), draft: Vec::new() })
    }
}

/// One recording in progress. Audio is 16 kHz mono.
pub struct Dictation<'m> {
    session: Session<'m>,
    fixed: Vec<Word>,
    draft: Vec<Word>,
}

impl Dictation<'_> {
    /// The whole text so far, when this audio changed it.
    pub fn push(&mut self, pcm: &[f32]) -> Option<String> {
        let events = self.session.push(pcm);
        self.apply(events).then(|| self.text())
    }

    pub fn finish(mut self) -> String {
        let events = self.session.finish();
        self.apply(events);
        self.draft.clear();
        self.text()
    }

    fn apply(&mut self, events: Vec<Event>) -> bool {
        let mut changed = false;
        for event in events {
            match event {
                Event::Commit(words) => {
                    self.fixed.extend(words);
                    self.draft.clear();
                }
                Event::Replace(words) => {
                    self.fixed = words;
                    self.draft.clear();
                }
                Event::Partial { mut open, tail } => {
                    open.extend(tail);
                    self.draft = open;
                }
                Event::Eou { .. } => continue,
            }
            changed = true;
        }
        changed
    }

    fn text(&self) -> String {
        join_words(self.fixed.iter().chain(&self.draft))
    }
}

/// Words with single spaces between them, and none around line breaks.
fn join_words<'a>(words: impl Iterator<Item = &'a Word>) -> String {
    let mut out = String::new();
    for w in words {
        if !(w.join || out.is_empty() || out.ends_with('\n') || w.text.starts_with('\n')) {
            out.push(' ');
        }
        out.push_str(&w.text);
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, join: bool) -> Word {
        Word { text: text.into(), start: 0.0, end: 0.0, join }
    }

    #[test]
    fn joins_words_and_paragraphs() {
        let words = [word("Привет,", false), word("мир.", false), word("\n\n", true), word("Как", false), word("дела?", false)];
        assert_eq!(join_words(words.iter()), "Привет, мир.\n\nКак дела?");
        assert_eq!(join_words([word("\n", true)].iter()), "");
    }
}
