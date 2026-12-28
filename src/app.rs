//! What the program does, without its looks: one thread takes commands and audio, and reports a [`View`] to draw.

use crate::{
    asr::{Dictation, ModelId, Recognizer},
    audio::{self, Heard},
    download::{self, TRANSLATION_MODEL},
    insert,
    lang::Lang,
    settings::Settings,
    translate::Translator,
};
use std::{
    path::PathBuf,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// The button or the hotkey: start listening, or stop and type.
    Toggle,
    SetLang(Lang),
    SetTarget(Option<Lang>),
    /// Turns translation on, downloading the model first if it is not there.
    EnableTranslation,
    CancelDownload,
    DisableTranslation,
    Copy,
    /// Remembers the hotkey; the window is what listens to it.
    SetHotkey(String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Loading,
    Idle,
    Listening,
    Finishing,
    Translating,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Translation {
    Off,
    /// Bytes so far.
    Downloading(u64),
    Loading,
    On,
}

/// Everything the window shows.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub phase: Phase,
    pub lang: Lang,
    pub target: Option<Lang>,
    pub hotkey: String,
    pub translation: Translation,
    /// What was said, so far or in the end.
    pub text: String,
    pub translated: String,
    /// A problem or a hint, in the person's words.
    pub notice: Option<String>,
    /// Loudness of the microphone, 0 to 1.
    pub level: f32,
    pub seconds: u32,
}

enum Message {
    Command(Command),
    /// From the recording with this number.
    Heard(u64, Heard),
    Progress(u64),
    Downloaded(Result<PathBuf, download::Error>),
    /// From the translator with this number.
    TranslatorReady(u64, Result<(), String>),
    Translated(u64, Result<String, String>),
}

#[derive(Clone)]
pub struct Remote(Sender<Message>);

impl Remote {
    pub fn send(&self, command: Command) {
        let _ = self.0.send(Message::Command(command));
    }
}

struct Recording {
    stream: cpal::Stream,
    dictation: Dictation<'static>,
    samples: usize,
}

struct App {
    dir: PathBuf,
    settings: Settings,
    view: View,
    show: Box<dyn Fn(View) + Send>,
    shown: Instant,
    messages: Sender<Message>,
    recording: Option<Recording>,
    recordings: u64,
    /// Work for the translator thread.
    translator: Option<Sender<(String, Lang)>>,
    translators: u64,
    download: Option<Arc<AtomicBool>>,
}

/// Loaded once and kept: switching languages back is instant.
fn recognizer(lang: Lang) -> Result<&'static Recognizer, String> {
    static MODELS: [OnceLock<Result<Recognizer, String>>; 2] = [OnceLock::new(), OnceLock::new()];
    let id = ModelId::from(lang);
    MODELS[id as usize].get_or_init(|| Recognizer::load(id)).as_ref().map_err(Clone::clone)
}

/// Starts the program's thread. `show` gets every change of the view.
pub fn start(dir: PathBuf, show: impl Fn(View) + Send + 'static) -> (Remote, View) {
    let settings = Settings::load(&dir);
    let view = View {
        phase: Phase::Loading,
        lang: settings.lang,
        target: settings.target,
        hotkey: settings.hotkey.clone(),
        translation: Translation::Off,
        text: String::new(),
        translated: String::new(),
        notice: None,
        level: 0.0,
        seconds: 0,
    };
    let (tx, rx) = channel();
    let remote = Remote(tx.clone());
    let first = view.clone();
    thread::spawn(move || {
        App {
            dir,
            settings,
            view,
            show: Box::new(show),
            shown: Instant::now(),
            messages: tx,
            recording: None,
            recordings: 0,
            translator: None,
            translators: 0,
            download: None,
        }
        .run(rx)
    });
    (remote, first)
}

impl App {
    fn run(mut self, messages: Receiver<Message>) {
        self.prepare();
        if self.settings.translation && Translator::BUILT {
            match TRANSLATION_MODEL.installed(&self.dir) {
                Some(path) => self.load_translator(path),
                None => {
                    self.settings.translation = false;
                    self.save();
                }
            }
        }
        self.update();
        for message in messages {
            match message {
                Message::Command(c) => self.command(c),
                Message::Heard(n, heard) if n == self.recordings => self.heard(heard),
                Message::Heard(..) => {}
                Message::Progress(done) => {
                    if self.download.is_some() {
                        self.view.translation = Translation::Downloading(done);
                        self.update();
                    }
                }
                Message::Downloaded(result) => self.downloaded(result),
                Message::TranslatorReady(n, result) if n == self.translators => self.translator_ready(result),
                Message::Translated(n, result) if n == self.translators => self.translated(result),
                Message::TranslatorReady(..) | Message::Translated(..) => {}
            }
        }
    }

    fn update(&mut self) {
        self.shown = Instant::now();
        (self.show)(self.view.clone());
    }

    fn notice(&mut self, text: impl Into<String>) {
        self.view.notice = Some(text.into());
    }

    fn save(&mut self) {
        if let Err(e) = self.settings.save(&self.dir) {
            self.notice(format!("Не удалось сохранить настройки ({e})"));
        }
    }

    /// Loads the speech model of the current language.
    fn prepare(&mut self) {
        self.view.phase = Phase::Loading;
        self.update();
        if let Err(e) = recognizer(self.settings.lang) {
            self.notice(format!("Не удалось загрузить распознавание речи ({e})"));
        }
        self.view.phase = Phase::Idle;
    }

    fn command(&mut self, command: Command) {
        match command {
            Command::Toggle => match self.view.phase {
                Phase::Idle => self.listen(),
                Phase::Listening => self.finish(),
                Phase::Loading | Phase::Finishing | Phase::Translating => {}
            },
            // the language of a recording is set when it starts
            Command::SetLang(lang) if self.view.phase == Phase::Idle => {
                self.settings.set_lang(lang);
                (self.view.lang, self.view.target) = (lang, self.settings.target);
                self.save();
                self.prepare();
            }
            Command::SetTarget(target) if target.is_none_or(|t| self.settings.lang.targets().contains(&t)) => {
                self.settings.target = target;
                self.view.target = target;
                self.save();
            }
            Command::SetLang(_) | Command::SetTarget(_) => {}
            Command::EnableTranslation => self.enable_translation(),
            Command::CancelDownload => {
                if let Some(cancel) = &self.download {
                    cancel.store(true, Ordering::Relaxed);
                }
            }
            Command::DisableTranslation => {
                // the model leaves memory when its thread sees that nobody can send it work
                self.translator = None;
                self.translators += 1;
                self.settings.translation = false;
                self.view.translation = Translation::Off;
                if self.view.phase == Phase::Translating {
                    self.view.phase = Phase::Idle;
                }
                self.save();
            }
            Command::SetHotkey(hotkey) => {
                self.settings.hotkey = hotkey.clone();
                self.view.hotkey = hotkey;
                self.save();
            }
            Command::Copy => {
                let text = if self.view.translated.is_empty() { &self.view.text } else { &self.view.translated };
                if let Err(e) = insert::copy(text) {
                    self.notice(e);
                }
            }
        }
        self.update();
    }

    fn listen(&mut self) {
        self.view.notice = None;
        self.recordings += 1;
        let (n, tx) = (self.recordings, self.messages.clone());
        let started = recognizer(self.settings.lang).and_then(|r| r.start(self.settings.lang)).and_then(|dictation| {
            let stream = audio::listen(move |heard| {
                let _ = tx.send(Message::Heard(n, heard));
            })?;
            Ok(Recording { stream, dictation, samples: 0 })
        });
        match started {
            Ok(recording) => {
                self.recording = Some(recording);
                self.view.phase = Phase::Listening;
                self.view.text.clear();
                self.view.translated.clear();
                (self.view.level, self.view.seconds) = (0.0, 0);
            }
            Err(e) => self.notice(e),
        }
    }

    fn heard(&mut self, heard: Heard) {
        let Some(recording) = &mut self.recording else { return };
        match heard {
            Heard::Audio(audio) => {
                recording.samples += audio.len();
                self.view.seconds = (recording.samples / tinyasr::SAMPLE_RATE as usize) as u32;
                self.view.level = level(&audio);
                let draft = recording.dictation.push(&audio);
                let changed = draft.is_some();
                if let Some(text) = draft {
                    self.view.text = text;
                }
                if changed || self.shown.elapsed() > Duration::from_millis(60) {
                    self.update();
                }
            }
            Heard::Lost(e) => {
                self.finish();
                self.notice(format!("Микрофон отключился. Текст до этого места сохранён ({e})"));
                self.update();
            }
        }
    }

    fn finish(&mut self) {
        let Some(recording) = self.recording.take() else { return };
        // what is still on its way from the microphone belongs to no recording
        self.recordings += 1;
        drop(recording.stream);
        self.view.phase = Phase::Finishing;
        self.view.level = 0.0;
        self.update();
        self.view.text = recording.dictation.finish();
        self.view.phase = Phase::Idle;
        if self.view.text.is_empty() {
            return self.notice("Речь не распознана. Проверьте микрофон и язык");
        }
        let Some(target) = self.settings.target.filter(|_| self.settings.translation && Translator::BUILT) else {
            return self.type_out(self.view.text.clone());
        };
        match &self.translator {
            Some(jobs) if jobs.send((self.view.text.clone(), target)).is_ok() => {
                self.view.phase = Phase::Translating;
            }
            _ => self.notice("Переводчик не запущен. Текст можно скопировать"),
        }
    }

    fn type_out(&mut self, text: String) {
        if let Err(e) = insert::paste(&text) {
            self.notice(e);
        }
    }

    fn translated(&mut self, result: Result<String, String>) {
        if self.view.phase != Phase::Translating {
            return;
        }
        self.view.phase = Phase::Idle;
        match result {
            Ok(text) => {
                self.view.translated = text.clone();
                self.update();
                self.type_out(text);
            }
            Err(e) => self.notice(format!("Не удалось перевести, ничего не вставлено. Оригинал можно скопировать ({e})")),
        }
        self.update();
    }

    fn enable_translation(&mut self) {
        if self.view.translation != Translation::Off {
            return;
        }
        self.view.notice = None;
        if !Translator::supported() {
            return self.notice("Процессор этого компьютера слишком старый для перевода. Диктовка работает как обычно");
        }
        if let Some(path) = TRANSLATION_MODEL.installed(&self.dir) {
            return self.load_translator(path);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.download = Some(cancel.clone());
        self.view.translation = Translation::Downloading(0);
        let (dir, tx) = (self.dir.clone(), self.messages.clone());
        thread::spawn(move || {
            let mut sent: Option<Instant> = None;
            let result = download::fetch(&TRANSLATION_MODEL, &dir, &cancel, |done| {
                if sent.is_none_or(|t| t.elapsed() > Duration::from_millis(200)) {
                    sent = Some(Instant::now());
                    let _ = tx.send(Message::Progress(done));
                }
            });
            let _ = tx.send(Message::Downloaded(result));
        });
    }

    fn downloaded(&mut self, result: Result<PathBuf, download::Error>) {
        self.download = None;
        self.view.translation = Translation::Off;
        match result {
            Ok(path) => self.load_translator(path),
            Err(download::Error::Cancelled) => {}
            Err(e) => self.notice(e.to_string()),
        }
        self.update();
    }

    /// Loads the model on its own thread, which then translates until its sender is dropped.
    fn load_translator(&mut self, path: PathBuf) {
        self.translators += 1;
        let (n, tx) = (self.translators, self.messages.clone());
        let (jobs, work) = channel::<(String, Lang)>();
        self.translator = Some(jobs);
        self.view.translation = Translation::Loading;
        thread::spawn(move || {
            let model = match Translator::load(&path) {
                Ok(model) => model,
                Err(e) => {
                    let _ = tx.send(Message::TranslatorReady(n, Err(e)));
                    return;
                }
            };
            let _ = tx.send(Message::TranslatorReady(n, Ok(())));
            for (text, target) in work {
                let _ = tx.send(Message::Translated(n, model.translate(&text, target)));
            }
        });
    }

    fn translator_ready(&mut self, result: Result<(), String>) {
        match result {
            Ok(()) => {
                self.view.translation = Translation::On;
                // just turned on: translate, rather than wait to be asked again
                if !self.settings.translation {
                    self.settings.translation = true;
                    self.settings.target = Some(self.settings.lang.targets()[0]);
                    self.view.target = self.settings.target;
                    self.save();
                }
            }
            Err(e) => {
                self.translator = None;
                self.view.translation = Translation::Off;
                self.settings.translation = false;
                if self.view.phase == Phase::Translating {
                    self.view.phase = Phase::Idle;
                }
                self.notice(format!("Не удалось запустить перевод. Возможно, не хватает памяти ({e})"));
            }
        }
        self.update();
    }
}

/// Loudness as the eye expects it: 0 at -50 dB, 1 at -10 dB.
fn level(audio: &[f32]) -> f32 {
    let power = audio.iter().map(|x| x * x).sum::<f32>() / audio.len().max(1) as f32;
    ((10.0 * power.max(1e-10).log10() + 50.0) / 40.0).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_spans_quiet_to_loud() {
        assert_eq!(level(&[]), 0.0);
        assert_eq!(level(&[0.0; 160]), 0.0);
        assert_eq!(level(&[0.9; 160]), 1.0);
        assert!((0.3..0.7).contains(&level(&[0.03; 160])));
    }
}
