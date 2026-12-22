//! Dictation and transcription through SenseVoice. The window captures the
//! audio on every host; samples come in, a sentence goes out.
//!
//! The recognizer is built on first use and kept. [`AsrHandle::status`] takes
//! no lock, as Settings asks for it while an utterance decodes.

pub mod segments;
pub mod sense_voice;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use serde::Serialize;

use crate::specs::{SENSE_VOICE, SILERO_VAD};
use sapling_models::{self as models, available_threads, ModelSpec};
use sense_voice::{SenseVoice, SenseVoiceConfig};

/// Beside `tts/` in the app-data directory, so neither install sees the other's
/// staging trees.
pub const ASR_DIR: &str = "asr";

/// What the window sends and the recognizer is fed. A mismatch is no error
/// anywhere, only a wrong transcript.
pub const SAMPLE_RATE: i32 = 16_000;

/// The BCP-47 primary subtags this model covers: `src/lib/asr/` offers this
/// host for these languages only.
pub const LANGUAGES: &[&str] = &["zh", "en", "ja", "ko", "yue"];

/// What `asr_status` answers. Serialized camelCase because it is read by
/// TypeScript, and the field names are `native.ts`'s `NativeAsrStatus`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AsrStatus {
    /// The model this host would use, for the Settings copy.
    pub model: &'static str,
    /// Every file the recognizer config names is present.
    pub installed: bool,
    /// Bytes the model occupies on disk; 0 while it is not installed.
    pub bytes: u64,
    /// Bytes a fresh install downloads — the pinned archive size.
    pub download_bytes: u64,
    /// Whether the recognizer is loaded and warm in this process.
    pub loaded: bool,
    /// The languages this host can transcribe: [`LANGUAGES`].
    pub languages: &'static [&'static str],
}

/// Dictation: where its model lives, and the recognizer once it has been
/// loaded.
pub struct AsrHandle {
    /// `<app-data>/asr`.
    dir: PathBuf,
    spec: &'static ModelSpec,
    /// `None` until the first utterance; kept for the life of the process.
    engine: Mutex<Option<SenseVoice>>,
    /// Whether [`engine`](Self::engine) holds a model, readable *without* that
    /// lock — which is the only reason it exists. See the module header.
    loaded: AtomicBool,
    /// What the installed model occupies on disk, latched the first time every
    /// file the recognizer names is present.
    installed: OnceLock<u64>,
    /// Held for the length of an install, so two taps do not download twice. No
    /// reader takes it.
    installing: Mutex<()>,
}

impl AsrHandle {
    /// A handle over the app-data directory. Touches no disk and loads
    /// nothing — a learner who never taps 🎤 pays for none of this.
    pub fn new(app_data_dir: &Path) -> AsrHandle {
        AsrHandle {
            dir: app_data_dir.join(ASR_DIR),
            spec: &SENSE_VOICE,
            engine: Mutex::new(None),
            loaded: AtomicBool::new(false),
            installed: OnceLock::new(),
            installing: Mutex::new(()),
        }
    }

    /// What Settings and the window's one probe read. Waits on nothing.
    pub fn status(&self) -> AsrStatus {
        let installed = self.installed_bytes();
        AsrStatus {
            model: self.spec.dir,
            installed: installed.is_some(),
            bytes: installed.unwrap_or(0),
            download_bytes: self.spec.bytes,
            // Relaxed: nothing is published through this flag.
            loaded: self.loaded.load(Ordering::Relaxed),
            languages: LANGUAGES,
        }
    }

    /// What the model costs on disk, or `None` while it is not all here.
    /// Latched once known.
    fn installed_bytes(&self) -> Option<u64> {
        if let Some(bytes) = self.installed.get() {
            return Some(*bytes);
        }
        if !self.spec.installed_in(&self.dir) {
            return None;
        }
        Some(*self.installed.get_or_init(|| self.spec.bytes_in(&self.dir)))
    }

    /// Downloads and unpacks the model if it is not here; a second caller waits
    /// for the first.
    pub fn install(&self, on_progress: models::OnProgress<'_>) -> Result<(), String> {
        let _guard = self
            .installing
            .lock()
            .map_err(|_| "the previous dictation-model download failed badly".to_owned())?;
        self.spec.install(&self.dir, on_progress)?;
        SILERO_VAD.install(&self.dir, on_progress).map(|_| ())
    }

    /// Transcribes one utterance of 16-bit little-endian mono PCM at
    /// [`SAMPLE_RATE`]. Silence is an empty string, not an error. Blocking.
    pub fn transcribe(&self, pcm: &[u8]) -> Result<String, String> {
        let samples = decode_pcm16(pcm)?;
        // Nothing was said. Building a 239 MB ONNX session to be told so would
        // be the most expensive way to answer a question with no content.
        if samples.is_empty() {
            return Ok(String::new());
        }
        self.with_engine(|asr| asr.transcribe(&samples, SAMPLE_RATE))
    }

    /// Every span of speech in a stretch of a recording, as 16-bit LE mono PCM
    /// at [`SAMPLE_RATE`], each transcribed; times are from its first sample.
    pub fn segments(&self, pcm: &[u8]) -> Result<Vec<segments::SpeechSegment>, String> {
        let samples = decode_pcm16(pcm)?;
        if samples.is_empty() {
            return Ok(Vec::new());
        }
        if !SILERO_VAD.installed_in(&self.dir) {
            return Err("the voice-activity model is not downloaded yet".to_owned());
        }
        let vad = SILERO_VAD.path_in(&self.dir).to_string_lossy().into_owned();
        self.with_engine(|asr| segments::segments(asr, &vad, &samples))
    }

    /// Runs `work` on the recognizer, loading it on the first call.
    fn with_engine<T>(
        &self,
        work: impl FnOnce(&SenseVoice) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut engine = self
            .engine
            .lock()
            .map_err(|_| "the recognizer failed and cannot be reused".to_owned())?;
        if engine.is_none() {
            *engine = Some(self.load()?);
            // Published beside the engine rather than inside it, so `status`
            // can answer "warm" without waiting for this call to finish.
            self.loaded.store(true, Ordering::Relaxed);
        }
        work(engine.as_ref().expect("the recognizer was just loaded"))
    }

    /// Builds the recognizer over the installed files. No install lock: the
    /// live path is a whole model or nothing (`sapling_models`).
    fn load(&self) -> Result<SenseVoice, String> {
        if !self.spec.installed_in(&self.dir) {
            return Err("the dictation model is not downloaded yet".to_owned());
        }
        let dir = self.spec.dir_in(&self.dir);
        let path = |file: &str| dir.join(file).to_string_lossy().into_owned();

        SenseVoice::load(&SenseVoiceConfig {
            model: path("model.int8.onnx"),
            tokens: path("tokens.txt"),
            // The whole machine on a desktop, capped on a phone — the same
            // answer the voice gets, and for the same reason.
            num_threads: available_threads(),
        })
    }
}

/// 16-bit little-endian PCM to `f32` samples in [-1, 1]. Dividing by 32768
/// cannot overflow on `i16::MIN`.
fn decode_pcm16(pcm: &[u8]) -> Result<Vec<f32>, String> {
    if !pcm.len().is_multiple_of(2) {
        return Err(format!(
            "the audio is {} bytes, which is not whole 16-bit samples",
            pcm.len()
        ));
    }
    Ok(pcm
        .chunks_exact(2)
        .map(|pair| i16::from_le_bytes([pair[0], pair[1]]) as f32 / 32768.0)
        .collect())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn the_languages_are_the_ones_the_model_was_trained_on() {
        // `yue` rather than a `zh-` region: Cantonese is its own language in
        // this app (`languages.ts`).
        assert_eq!(LANGUAGES, &["zh", "en", "ja", "ko", "yue"]);
        assert!(LANGUAGES.iter().all(|tag| !tag.contains('-')));
    }

    #[test]
    fn a_handle_over_an_empty_directory_reports_nothing_installed() {
        let status = AsrHandle::new(Path::new("/nonexistent/sapling")).status();

        assert!(!status.installed);
        assert!(!status.loaded);
        assert_eq!(status.bytes, 0);
        assert_eq!(status.download_bytes, SENSE_VOICE.bytes);
        assert_eq!(status.model, SENSE_VOICE.dir);
        assert_eq!(status.languages, LANGUAGES);
    }

    #[test]
    fn transcription_without_a_model_is_an_error_and_not_a_crash() {
        let handle = AsrHandle::new(Path::new("/nonexistent/sapling"));

        // One sample, so the empty-audio shortcut does not answer first.
        let failure = handle.transcribe(&[0x00, 0x10]).unwrap_err();
        assert!(failure.contains("not downloaded"), "{failure}");
        assert!(!handle.status().loaded, "a load that failed is not warm");
    }

    #[test]
    fn an_empty_utterance_is_an_empty_transcript_and_never_loads_the_model() {
        // An empty utterance ends silently, without paying for an ONNX session.
        let handle = AsrHandle::new(Path::new("/nonexistent/sapling"));

        assert_eq!(handle.transcribe(&[]).unwrap(), "");
        assert!(!handle.status().loaded);
    }

    #[test]
    fn segments_of_nothing_are_none_and_without_a_vad_an_error() {
        let handle = AsrHandle::new(Path::new("/nonexistent/sapling"));

        assert_eq!(handle.segments(&[]).unwrap(), vec![]);
        let failure = handle.segments(&[0x00, 0x10]).unwrap_err();
        assert!(failure.contains("voice-activity"), "{failure}");
        assert!(!handle.status().loaded, "no model was loaded for it");
    }

    #[test]
    fn half_a_sample_is_a_caller_bug_and_says_so() {
        let handle = AsrHandle::new(Path::new("/nonexistent/sapling"));

        let failure = handle.transcribe(&[0x01, 0x02, 0x03]).unwrap_err();
        assert!(failure.contains("16-bit samples"), "{failure}");
    }

    #[test]
    fn pcm_decodes_to_the_range_sherpa_onnx_wants() {
        let decoded = decode_pcm16(&[
            0x00, 0x00, // 0
            0x00, 0x40, // 16384 -> 0.5
            0x00, 0xc0, // -16384 -> -0.5
            0x00, 0x80, // i16::MIN -> -1.0 exactly, which 32767 would not give
        ])
        .unwrap();

        assert_eq!(decoded, vec![0.0, 0.5, -0.5, -1.0]);
    }

    #[test]
    fn status_answers_while_an_utterance_holds_the_recognizer() {
        let handle = AsrHandle::new(Path::new("/nonexistent/sapling"));
        // The lock `transcribe` holds; if `status` took it too, this test would
        // hang.
        let engine = handle.engine.lock().expect("the recognizer lock is free");

        let status = handle.status();

        assert!(!status.loaded);
        assert!(!status.installed);
        drop(engine);
    }

    #[test]
    fn status_does_not_wait_for_an_install_to_finish() {
        let root = fake_model("installing");
        let handle = AsrHandle::new(&root);
        // What `install` holds while it downloads and unpacks. The live path is
        // a whole model or nothing, so a reader needs no protection from it.
        let installing = handle.installing.lock().expect("the install lock is free");

        let status = handle.status();

        assert!(
            status.installed,
            "the live path is a model or it is nothing"
        );
        assert_eq!(status.bytes, SENSE_VOICE.files.len() as u64);

        drop(installing);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_tree_that_is_still_unpacking_is_neither_installed_nor_loadable() {
        let root = temp_root("unpacking");
        let models = root.join(ASR_DIR);
        write_model(&SENSE_VOICE.staging_in(&models), &SENSE_VOICE.files[1..]);
        let handle = AsrHandle::new(&root);

        assert!(!handle.status().installed, "a staging tree is not a model");
        let failure = handle
            .load()
            .err()
            .expect("there is no model to load")
            .to_owned();
        assert!(failure.contains("not downloaded"), "{failure}");

        fs::remove_dir_all(&root).unwrap();
    }

    /// An app-data directory whose model is complete: every file the recognizer
    /// names, one byte each.
    fn fake_model(name: &str) -> PathBuf {
        let root = temp_root(name);
        write_model(&root.join(ASR_DIR), SENSE_VOICE.files);
        root
    }

    /// An empty directory of this test's own, standing in for app-data.
    fn temp_root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "sapling-asr-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&root);
        root
    }

    /// Writes a model tree under `models_dir`, one byte per file.
    fn write_model(models_dir: &Path, files: &[&str]) {
        let dir = SENSE_VOICE.dir_in(models_dir);
        for file in files {
            let path = dir.join(file);
            fs::create_dir_all(path.parent().expect("every entry has a parent")).unwrap();
            fs::write(path, b"x").unwrap();
        }
    }
}
