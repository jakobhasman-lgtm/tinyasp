use serde::{Deserialize, Serialize};

/// A language the app can listen to or translate into.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    Ru,
    En,
    Tg,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Ru => "ru",
            Lang::En => "en",
            Lang::Tg => "tg",
        }
    }

    /// The name the translation model expects in its prompt.
    pub fn english_name(self) -> &'static str {
        match self {
            Lang::Ru => "Russian",
            Lang::En => "English",
            Lang::Tg => "Tajik",
        }
    }

    /// Languages this one can be translated into.
    pub fn targets(self) -> &'static [Lang] {
        match self {
            Lang::Ru => &[Lang::En, Lang::Tg],
            Lang::En | Lang::Tg => &[Lang::Ru],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Lang::*;

    #[test]
    fn exactly_the_four_pairs() {
        let pairs: Vec<_> = [Ru, En, Tg].iter().flat_map(|f| f.targets().iter().map(move |t| (*f, *t))).collect();
        assert_eq!(pairs, [(Ru, En), (Ru, Tg), (En, Ru), (Tg, Ru)]);
    }
}
