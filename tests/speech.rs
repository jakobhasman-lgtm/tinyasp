//! Recognizes real recordings (FLEURS, CC BY 4.0), fed in microphone-sized pieces.

use std::path::Path;
use tiny_dictation::{asr::{ModelId, Recognizer}, lang::Lang};

fn words(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// Word error rate: edits / reference words.
fn wer(want: &str, got: &str) -> f32 {
    let (a, b) = (words(want), words(got));
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut diag = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let next = (diag + usize::from(x != y)).min(row[j] + 1).min(row[j + 1] + 1);
            diag = std::mem::replace(&mut row[j + 1], next);
        }
    }
    row[b.len()] as f32 / a.len() as f32
}

fn check(lang: Lang, max_mean_wer: f32) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let model = Recognizer::load(ModelId::from(lang)).unwrap();
    let mut total = 0.0;
    for i in 0..3 {
        let base = dir.join(format!("{}_{i}", lang.code()));
        let want = std::fs::read_to_string(base.with_extension("txt")).unwrap();
        let audio: Vec<f32> = hound::WavReader::open(base.with_extension("wav")).unwrap().into_samples::<f32>().map(|s| s.unwrap()).collect();
        let t0 = std::time::Instant::now();
        let mut d = model.start(lang).unwrap();
        let drafts = audio.chunks(320).filter_map(|c| d.push(c)).count();
        let got = d.finish();
        let e = wer(&want, &got);
        println!("{} {i}: wer {e:.2}, {drafts} drafts, {:.1}s audio in {:.1}s\n  want {}\n  got  {got}", lang.code(), audio.len() as f32 / 16e3, t0.elapsed().as_secs_f32(), want.trim());
        assert!(drafts > 0);
        total += e / 3.0;
    }
    assert!(total <= max_mean_wer, "mean wer {total}");
}

#[test]
fn russian() {
    check(Lang::Ru, 0.15);
}

#[test]
fn english() {
    check(Lang::En, 0.2);
}

#[test]
fn tajik() {
    check(Lang::Tg, 0.25);
}

#[test]
fn silence_and_nothing_give_no_text() {
    let model = Recognizer::load(ModelId::EnRuUk).unwrap();
    assert_eq!(model.start(Lang::Ru).unwrap().finish(), "");
    let mut d = model.start(Lang::Ru).unwrap();
    d.push(&vec![0.0; 48_000]);
    assert_eq!(d.finish(), "");
}
