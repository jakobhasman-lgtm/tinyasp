//! Needs the 1.35 GB model: TRANSLATION_MODEL=<path> cargo test --release --test translation -- --ignored --nocapture

use std::{path::Path, time::Instant};
use tiny_dictation::{lang::Lang, translate::Translator};

#[test]
#[ignore]
fn translates_all_four_ways() {
    let path = std::env::var("TRANSLATION_MODEL").unwrap();
    let t0 = Instant::now();
    let t = Translator::load(Path::new(&path)).unwrap();
    println!("loaded in {:.1}s", t0.elapsed().as_secs_f32());
    let ru = "Привет! Давай созвонимся завтра в десять утра и обсудим договор.";
    for (text, to, any_of) in [
        (ru, Lang::En, &["tomorrow"][..]),
        ("Hi! Let's have a call tomorrow at ten in the morning and discuss the contract.", Lang::Ru, &["завтра"]),
        (ru, Lang::Tg, &["фардо", "пагоҳ"]),
        ("Салом! Биёед фардо соати даҳи саҳар занг занем ва шартномаро муҳокима кунем.", Lang::Ru, &["завтра"]),
    ] {
        let t0 = Instant::now();
        let got = t.translate(text, to).unwrap();
        println!("{:.1}s -> {to:?}: {got}", t0.elapsed().as_secs_f32());
        assert!(any_of.iter().any(|w| got.to_lowercase().contains(w)), "{got}");
        assert!(!got.contains('\n') && !got.contains('<'));
    }
}
