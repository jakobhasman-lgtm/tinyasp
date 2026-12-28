//! Stands in for the translator in builds without the `translation` feature.

use crate::lang::Lang;
use std::path::Path;

pub enum Translator {}

impl Translator {
    /// Whether this build has translation at all.
    pub const BUILT: bool = false;

    pub fn supported() -> bool {
        false
    }

    pub fn load(_: &Path) -> Result<Translator, String> {
        Err("эта сборка без перевода".into())
    }

    pub fn translate(&self, _: &str, _: Lang) -> Result<String, String> {
        match *self {}
    }
}
