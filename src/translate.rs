//! Offline translation with Hy-MT3 through llama.cpp.

use crate::lang::Lang;
use llama_cpp_2::{
    context::params::LlamaContextParams,
    llama_backend::LlamaBackend,
    llama_batch::LlamaBatch,
    model::{LlamaChatMessage, LlamaModel, params::LlamaModelParams},
    sampling::LlamaSampler,
};
use std::{num::NonZeroU32, path::Path, sync::OnceLock};

/// Longest text (in characters) given to the model at once.
const PIECE: usize = 1000;
const MAX_CONTEXT: usize = 8192;

fn backend() -> Result<&'static LlamaBackend, String> {
    static BACKEND: OnceLock<Result<LlamaBackend, String>> = OnceLock::new();
    BACKEND
        .get_or_init(|| {
            let mut b = LlamaBackend::init().map_err(|e| e.to_string())?;
            b.void_logs();
            Ok(b)
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// The prompt Tencent documents for plain translation.
fn prompt(text: &str, to: Lang) -> String {
    format!(
        "Translate the following text into {}. Note that you should only output the translated result without any additional explanation:\n\n{text}",
        to.english_name()
    )
}

/// Cuts text after line breaks and sentence ends into pieces of at most `max` characters; joined, they are the text.
fn split(text: &str, max: usize) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some((limit, _)) = rest.char_indices().nth(max) {
        let head = &rest[..limit];
        let cut = head
            .rfind('\n')
            .or_else(|| head.rmatch_indices([' ']).find(|(i, _)| head[..*i].ends_with(['.', '!', '?', '…'])).map(|(i, _)| i))
            .or_else(|| head.rfind(' '))
            .map_or(limit, |i| i + 1);
        out.push(&rest[..cut]);
        rest = &rest[cut..];
    }
    if !rest.is_empty() {
        out.push(rest);
    }
    out
}

pub struct Translator(LlamaModel);

impl Translator {
    /// Whether this build has translation at all.
    pub const BUILT: bool = true;

    /// llama.cpp is built for AVX2 on x86 (see .cargo/config.toml); without it the program would crash.
    pub fn supported() -> bool {
        #[cfg(target_arch = "x86_64")]
        return is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") && is_x86_feature_detected!("f16c");
        #[cfg(not(target_arch = "x86_64"))]
        true
    }

    pub fn load(path: &Path) -> Result<Translator, String> {
        let params = LlamaModelParams::default().with_n_gpu_layers(if cfg!(target_os = "macos") { 999 } else { 0 });
        LlamaModel::load_from_file(backend()?, path, &params).map(Translator).map_err(|e| e.to_string())
    }

    pub fn translate(&self, text: &str, to: Lang) -> Result<String, String> {
        let mut out = String::new();
        for piece in split(text, PIECE) {
            let body = piece.trim();
            if body.is_empty() {
                out.push_str(piece);
                continue;
            }
            out.push_str(&piece[..piece.len() - piece.trim_start().len()]);
            out.push_str(&self.piece(body, to)?);
            out.push_str(&piece[piece.trim_end().len()..]);
        }
        Ok(out.trim().to_string())
    }

    fn piece(&self, text: &str, to: Lang) -> Result<String, String> {
        let vocab = self.0.vocab();
        let template = self.0.chat_template(None).map_err(|e| e.to_string())?;
        let message = LlamaChatMessage::new("user".into(), prompt(text, to)).map_err(|e| e.to_string())?;
        let input = self.0.apply_chat_template(&template, &[message], true).map_err(|e| e.to_string())?;
        // the template writes its own special tokens
        let tokens = vocab.tokenize(input.as_bytes(), false, true);
        let budget = tokens.len() * 3 + 64;
        let size = tokens.len() + budget;
        if size > MAX_CONTEXT {
            return Err("текст слишком длинный".into());
        }
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8)) as i32;
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(size as u32))
            .with_n_batch(tokens.len() as u32)
            .with_n_threads(threads)
            .with_n_threads_batch(threads);
        let mut ctx = self.0.new_context(backend()?, params).map_err(|e| e.to_string())?;
        // always the most likely word: the same phrase is always translated the same way
        let mut sampler = LlamaSampler::chain_simple([LlamaSampler::penalties(vocab.n_tokens(), 64, 1.05, 0.0, 0.0), LlamaSampler::greedy()]);
        let mut batch = LlamaBatch::new(tokens.len(), 1);
        batch.add_sequence(&tokens, 0, false).map_err(|e| e.to_string())?;

        let mut bytes = Vec::new();
        for at in tokens.len()..size {
            ctx.decode(&mut batch).map_err(|e| e.to_string())?;
            let token = sampler.sample(&ctx, batch.n_tokens() - 1);
            if vocab.is_eog(token) {
                return String::from_utf8(bytes).map(|s| s.trim().to_string()).map_err(|e| e.to_string());
            }
            bytes.extend(vocab.token_to_piece(token, false, None));
            batch.clear();
            batch.add(token, at as i32, &[0], true).map_err(|e| e.to_string())?;
        }
        Err("модель не закончила перевод".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_is_cut_at_sentence_ends() {
        let text = "Раз два. Три четыре пять.\nШесть семь восемь девять";
        for max in 1..60 {
            let parts = split(text, max);
            assert_eq!(parts.concat(), text);
            assert!(parts.iter().all(|p| p.chars().count() <= max), "{max}: {parts:?}");
        }
        assert_eq!(split(text, 30), ["Раз два. Три четыре пять.\n", "Шесть семь восемь девять"]);
        assert_eq!(split(text, 20), ["Раз два. ", "Три четыре пять.\n", "Шесть семь восемь ", "девять"]);
        assert!(split("", 5).is_empty());
    }
}
