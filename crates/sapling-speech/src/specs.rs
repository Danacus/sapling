//! Every model this crate downloads, pinned: URL, exact size, sha256 and the
//! files that must exist.

use sapling_models::{ModelFile, ModelSpec};

/// Kokoro multi-lang v1.1: 103 speakers, Mandarin and English. fp32, not int8,
/// because the int8 WASM build returns NaN samples and both hosts must sound
/// the same.
pub const KOKORO: ModelSpec = ModelSpec {
    dir: "kokoro-multi-lang-v1_1",
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/kokoro-multi-lang-v1_1.tar.bz2",
    bytes: 364_816_464,
    sha256: "a3f4c73d043860e3fd2e5b06f36795eb81de0fc8e8de6df703245edddd87dbad",
    files: &[
        "model.onnx",
        "voices.bin",
        "tokens.txt",
        "lexicon-us-en.txt",
        "lexicon-zh.txt",
        "date-zh.fst",
        "number-zh.fst",
        "espeak-ng-data/phontab",
        "dict/jieba.dict.utf8",
    ],
};

/// Single-speaker Cantonese VITS model, converted and published by k2-fsa.
pub const CANTONESE_VITS: ModelSpec = ModelSpec {
    dir: "vits-cantonese-hf-xiaomaiiwn",
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-cantonese-hf-xiaomaiiwn.tar.bz2",
    bytes: 107_995_442,
    sha256: "bf3013cd4be34f531b7e514e708d835584dd60c9ad6eaf467ac1402005c04e46",
    files: &[
        "vits-cantonese-hf-xiaomaiiwn.onnx",
        "tokens.txt",
        "lexicon.txt",
        "rule.fst",
    ],
};

/// SenseVoice small, int8, covering zh, en, ja, ko and yue. The int8-only
/// archive: the combined one is a gigabyte, for the same file.
pub const SENSE_VOICE: ModelSpec = ModelSpec {
    dir: "sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2024-07-17",
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2024-07-17.tar.bz2",
    bytes: 163_002_883,
    sha256: "7d1efa2138a65b0b488df37f8b89e3d91a60676e416f515b952358d83dfd347e",
    files: &["model.int8.onnx", "tokens.txt"],
};

/// Silero VAD, one file, which cuts a whole recording into spans
/// (`asr::segments`). Dictation does not use it.
pub const SILERO_VAD: ModelFile = ModelFile {
    name: "silero_vad.onnx",
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/silero_vad.onnx",
    bytes: 643_854,
    sha256: "9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6",
};

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn the_vad_is_one_pinned_release_file() {
        assert!(SILERO_VAD
            .url
            .starts_with("https://github.com/k2-fsa/sherpa-onnx/releases/download/"));
        assert!(SILERO_VAD.url.ends_with(SILERO_VAD.name));
        assert_eq!(SILERO_VAD.bytes, 643_854);
        assert_eq!(SILERO_VAD.sha256.len(), 64);
    }

    #[test]
    fn every_pin_names_an_immutable_release_asset() {
        for spec in [&KOKORO, &CANTONESE_VITS, &SENSE_VOICE] {
            // A tag, not `latest` or a branch: the bytes behind a pinned hash
            // may not change.
            assert!(
                spec.url
                    .starts_with("https://github.com/k2-fsa/sherpa-onnx/releases/download/"),
                "{}",
                spec.url
            );
            // The URL ends in the archive the progress key names, which is what
            // makes one `dir` enough to describe the whole install.
            assert!(spec.url.ends_with(&spec.download_step()), "{}", spec.url);
            assert_eq!(spec.sha256.len(), 64);
            assert!(spec
                .sha256
                .chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_uppercase()));
            assert!(!spec.files.is_empty());
        }

        // The published sizes of the two release assets, which is also what
        // each download refuses to exceed by a byte.
        assert_eq!(KOKORO.bytes, 364_816_464);
        assert_eq!(SENSE_VOICE.bytes, 163_002_883);
    }

    #[test]
    fn the_two_progress_keys_of_one_model_are_distinct_and_named_after_it() {
        assert_eq!(
            KOKORO.download_step(),
            "kokoro-multi-lang-v1_1.tar.bz2",
            "the key `tts-model` has always summed"
        );
        assert_eq!(KOKORO.extract_step(), "kokoro-multi-lang-v1_1 (unpacking)");
        assert_ne!(SENSE_VOICE.download_step(), SENSE_VOICE.extract_step());
        assert_ne!(SENSE_VOICE.download_step(), KOKORO.download_step());
    }

    #[test]
    fn an_absent_model_is_neither_installed_nor_counted() {
        let missing = Path::new("/nonexistent/sapling-models");

        assert!(!KOKORO.installed_in(missing));
        assert_eq!(KOKORO.bytes_in(missing), 0);
        assert!(!SENSE_VOICE.installed_in(missing));
    }
}
