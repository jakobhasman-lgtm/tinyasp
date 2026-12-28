# Tiny Dictation Implementation Plan

**Goal:** Push-button dictation into the focused app, with optional offline translation.
**Architecture:** One Dioxus Desktop crate. `app.rs` is a thread that takes commands and audio and reports a `View`; `ui/` draws it with Rust UI components; the translator has its own thread.
**Tech Stack:** Rust, Dioxus 0.7 desktop, Rust UI, tinyasr (vendored), cpal, enigo, arboard, llama-cpp-2, ureq.
**Spec:** docs/superpowers/specs/2026-12-28-tiny-dictation-design.md

## Global Constraints
- Speech languages exactly `ru`, `en`, `tg`; pairs exactly en-ru, ru-en, ru-tg, tg-ru. Translation off by default.
- Audio never leaves the process or reaches disk. License GPL-3.0-or-later.
- Model: tencent/Hy-MT3-1.8B-GGUF @ 02969629feae5b30a9c084179517a5de188f8862, `Hy-MT3-1.8B-Q4_K_M.gguf`, 1348432160 bytes, sha256 bae6e591103654ff43ef0de7d1492f6e6df1f955505f6bb2cc52e86fc399a942.

## Review Focus
- Hotkey modifiers still held when pasting: release them first.
- Silence or a very short recording: nothing pasted, message shown.
- Download cut off or corrupted: resumes; a bad hash is deleted, never loaded.
- Microphone missing or refused: message, app keeps running.
- 44.1/48 kHz stereo input: resampled to 16 kHz mono.

## Tasks
- [x] 1. `asr.rs`: `Recognizer::load(lang)`, live session -> `Draft`/final text; `text.rs`: `join_words`. Test: FLEURS ru/en/tg recordings, streamed in 20 ms pieces; silence gives "".
- [x] 2. `resample.rs`: `Resampler::new(rate, channels)`, `push(&[f32]) -> Vec<f32>`. Test: length and tone at 44.1/48 kHz, same result for any split.
- [x] 3. `download.rs`: `fetch(spec, dir, cancel, progress)`. Test with a local server: full, resume, bad hash, cancel.
- [ ] 4. `translate.rs`: `Translator::load(path)`, `translate(text, target)`. Test: prompt text, four pairs only; ignored test with the real model.
- [ ] 5. `audio.rs`, `insert.rs`, `settings.rs`, `app.rs`: capture, paste, persistence, state machine.
- [ ] 6. `ui/`: window, tray, hotkey.
- [ ] 7. Run the app on Windows, paste into Notepad, build the release; macOS build instructions and CI workflow.
