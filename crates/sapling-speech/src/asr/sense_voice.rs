//! The recognizer: SenseVoice through k2-fsa's Rust API, one whole utterance at
//! a time.
//!
//! The language is `auto` because it is fixed when the engine is built, and
//! rebuilding means a fresh session over 239 MB.

use std::path::Path;

use sherpa_onnx::{
    OfflineModelConfig, OfflineRecognizer, OfflineRecognizerConfig, OfflineSenseVoiceModelConfig,
};

/// Everything sherpa-onnx needs to build the recognizer. Paths are absolute,
/// since the process's working directory is nothing this host controls.
pub struct SenseVoiceConfig {
    pub model: String,
    pub tokens: String,
    pub num_threads: i32,
}

/// Kept behind a `Mutex` by [`super::AsrHandle`]: sherpa-onnx makes no promise
/// about concurrent decoding.
pub struct SenseVoice {
    recognizer: OfflineRecognizer,
}

impl SenseVoice {
    /// The paths are checked here because the C API answers a bad configuration
    /// with a log line and a null pointer.
    pub fn load(config: &SenseVoiceConfig) -> Result<SenseVoice, String> {
        for path in [&config.model, &config.tokens] {
            if !Path::new(path).exists() {
                return Err(format!("dictation is missing {path}"));
            }
        }

        let recognizer = OfflineRecognizer::create(&OfflineRecognizerConfig {
            model_config: OfflineModelConfig {
                sense_voice: OfflineSenseVoiceModelConfig {
                    model: Some(config.model.clone()),
                    // The model identifies the language itself; see the module
                    // header.
                    language: Some("auto".to_owned()),
                    use_itn: true,
                },
                tokens: Some(config.tokens.clone()),
                num_threads: config.num_threads.max(1),
                debug: false,
                provider: Some("cpu".to_owned()),
                // Every other model family stays at its default, which is all
                // paths unset — that is how the C API is told "not this one".
                ..Default::default()
            },
            ..Default::default()
        })
        .ok_or_else(|| "sherpa-onnx refused the dictation configuration".to_owned())?;

        Ok(SenseVoice { recognizer })
    }

    /// Transcribes one utterance of 16 kHz mono samples in [-1, 1]. Seconds of
    /// CPU; an empty result is not an error.
    pub fn transcribe(&self, samples: &[f32], sample_rate: i32) -> Result<String, String> {
        let stream = self.recognizer.create_stream();
        stream.accept_waveform(sample_rate, samples);
        self.recognizer.decode(&stream);
        let result = stream
            .get_result()
            .ok_or_else(|| "the recognizer returned no result".to_owned())?;
        Ok(result.text.trim().to_owned())
    }
}
