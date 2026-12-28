use crate::{hotkey, lang::Lang};
use serde::{Deserialize, Serialize};
use std::{env, fs, path::{Path, PathBuf}};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: Lang,
    /// The person turned translation on.
    pub translation: bool,
    /// What to translate into; None: type what was said.
    pub target: Option<Lang>,
    /// Starts and stops a recording, as [`hotkey::parse`] reads it.
    pub hotkey: String,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { lang: Lang::Ru, translation: false, target: None, hotkey: hotkey::DEFAULT.into() }
    }
}

/// Where the program keeps its settings and the translation model.
pub fn data_dir() -> PathBuf {
    let base = if cfg!(target_os = "macos") {
        env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else {
        env::var_os("LOCALAPPDATA").map(PathBuf::from)
    };
    base.unwrap_or_else(env::temp_dir).join("TinyDictation")
}

impl Settings {
    /// Missing or damaged settings are the defaults.
    pub fn load(dir: &Path) -> Settings {
        let mut s: Settings = fs::read(dir.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        s.fix_target();
        s
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        fs::create_dir_all(dir)?;
        fs::write(dir.join("settings.json"), serde_json::to_vec_pretty(self)?)
    }

    pub fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
        self.fix_target();
    }

    /// Keeps to the pairs there are: with translation wanted, a target the new language lacks becomes its first one.
    fn fix_target(&mut self) {
        if self.target.is_some_and(|t| !self.lang.targets().contains(&t)) {
            self.target = Some(self.lang.targets()[0]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_follows_the_language() {
        let mut s = Settings { lang: Lang::Ru, translation: true, target: Some(Lang::Tg), ..Settings::default() };
        s.set_lang(Lang::Tg);
        assert_eq!(s.target, Some(Lang::Ru));
        s.set_lang(Lang::Ru);
        assert_eq!(s.target, Some(Lang::En));
        s.target = None;
        s.set_lang(Lang::En);
        assert_eq!(s.target, None);
    }

    #[test]
    fn saved_settings_come_back_and_damaged_ones_do_not_break_it() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Settings::load(dir.path()), Settings::default());
        assert!(!Settings::default().translation);
        let s = Settings { lang: Lang::Tg, translation: true, target: Some(Lang::Ru), hotkey: "F8".into() };
        s.save(dir.path()).unwrap();
        assert_eq!(Settings::load(dir.path()), s);
        // from before there was a choice of hotkey
        fs::write(dir.path().join("settings.json"), r#"{"lang":"tg"}"#).unwrap();
        assert_eq!(Settings::load(dir.path()), Settings { lang: Lang::Tg, ..Settings::default() });
        fs::write(dir.path().join("settings.json"), "{\"lang\":\"xx\"").unwrap();
        assert_eq!(Settings::load(dir.path()), Settings::default());
    }
}
