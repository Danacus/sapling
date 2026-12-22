//! The engine: Kokoro through k2-fsa's Rust API.
//!
//! The rule FSTs are not optional: without `date-zh.fst` and `number-zh.fst` an
//! Arabic digit in a Chinese sentence is read in English.

use std::ffi::CString;
use std::path::Path;

use sherpa_onnx::{
    GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsKokoroModelConfig,
    OfflineTtsModelConfig,
};

/// Everything sherpa-onnx needs to build the engine. Paths are absolute, since
/// the process's working directory is nothing this host controls.
pub struct KokoroConfig {
    pub model: String,
    pub voices: String,
    pub tokens: String,
    pub data_dir: String,
    /// The jieba dictionaries the Chinese frontend segments with.
    pub dict_dir: String,
    /// Comma-separated lexicon paths.
    pub lexicon: String,
    /// Comma-separated rule-FST paths — see the module header.
    pub rule_fsts: String,
    pub num_threads: i32,
    pub length_scale: f32,
    pub max_num_sentences: i32,
    pub silence_scale: f32,
}

/// One synthesized clip, owned by Rust.
pub struct Clip {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
}

/// Kept behind a `Mutex` by [`super::TtsHandle`]: sherpa-onnx makes no promise
/// about concurrent generation.
pub struct Kokoro {
    tts: OfflineTts,
    silence_scale: f32,
}

impl Kokoro {
    /// The paths are checked here because the C API answers a bad configuration
    /// with a log line and a null pointer.
    pub fn load(config: &KokoroConfig) -> Result<Kokoro, String> {
        for path in [
            &config.model,
            &config.voices,
            &config.tokens,
            &config.data_dir,
            &config.dict_dir,
        ] {
            if !Path::new(path).exists() {
                return Err(format!("the voice is missing {path}"));
            }
        }

        let tts = OfflineTts::create(&OfflineTtsConfig {
            model: OfflineTtsModelConfig {
                kokoro: OfflineTtsKokoroModelConfig {
                    model: Some(config.model.clone()),
                    voices: Some(config.voices.clone()),
                    tokens: Some(config.tokens.clone()),
                    data_dir: Some(config.data_dir.clone()),
                    length_scale: config.length_scale,
                    dict_dir: Some(config.dict_dir.clone()),
                    lexicon: Some(config.lexicon.clone()),
                    // Left unset: the multi-lingual model decides per run,
                    // which is the whole reason it is the one we ship.
                    lang: None,
                },
                num_threads: config.num_threads.max(1),
                debug: false,
                provider: Some("cpu".to_owned()),
                // Every other model family stays at its default, which is all
                // paths unset — that is how the C API is told "not this one".
                ..Default::default()
            },
            rule_fsts: Some(config.rule_fsts.clone()),
            max_num_sentences: config.max_num_sentences,
            silence_scale: config.silence_scale,
            ..Default::default()
        })
        .ok_or_else(|| "sherpa-onnx refused the voice configuration".to_owned())?;

        Ok(Kokoro {
            tts,
            silence_scale: config.silence_scale,
        })
    }

    /// The model's output rate, in Hz.
    pub fn sample_rate(&self) -> u32 {
        self.tts.sample_rate().max(1) as u32
    }

    /// How many voices `sid` may index.
    pub fn speakers(&self) -> i32 {
        self.tts.num_speakers()
    }

    /// Synthesizes one phrase. Seconds of CPU; never call it on a UI thread.
    pub fn generate(&mut self, text: &str, sid: i32, speed: f32) -> Result<Clip, String> {
        speakable(text)?;

        let audio = self
            .tts
            .generate_with_config(
                text,
                &GenerationConfig {
                    sid,
                    speed,
                    silence_scale: self.silence_scale,
                    ..Default::default()
                },
                // No progress callback: a phrase is one short generate, and the
                // caller is already off the main thread.
                None::<fn(&[f32], f32) -> bool>,
            )
            .ok_or_else(|| "the voice produced nothing".to_owned())?;

        Ok(Clip {
            samples: audio.samples().to_vec(),
            sample_rate: audio.sample_rate().max(1) as u32,
        })
    }
}

/// Rejects an interior NUL, on which the wrapper's `CString` would panic.
fn speakable(text: &str) -> Result<(), String> {
    CString::new(text)
        .map(|_| ())
        .map_err(|_| "the text contains a NUL byte".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_model_is_reported_and_not_a_null_engine() {
        // Matched rather than `unwrap_err`, which would want `Kokoro: Debug` —
        // and a `Debug` for a live ONNX session is worth less than nothing.
        let Err(failure) = Kokoro::load(&KokoroConfig {
            model: "/nonexistent/model.onnx".to_owned(),
            voices: "/nonexistent/voices.bin".to_owned(),
            tokens: "/nonexistent/tokens.txt".to_owned(),
            data_dir: "/nonexistent/espeak-ng-data".to_owned(),
            dict_dir: "/nonexistent/dict".to_owned(),
            lexicon: String::new(),
            rule_fsts: String::new(),
            num_threads: 1,
            length_scale: 1.0,
            max_num_sentences: 1,
            silence_scale: 0.2,
        }) else {
            panic!("a configuration pointing at nothing must not produce an engine");
        };

        assert!(failure.contains("/nonexistent/model.onnx"), "{failure}");
    }

    #[test]
    fn text_with_a_nul_byte_is_an_error() {
        assert!(speakable("hello\0world").is_err());
        assert!(speakable("你好").is_ok());
    }
}
