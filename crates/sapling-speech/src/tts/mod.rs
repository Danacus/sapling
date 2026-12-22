//! The neural voice: Kokoro, built on first use and kept, one phrase at a time.
//!
//! [`TtsHandle::status`] takes no lock, as Settings asks for it while a phrase
//! is synthesized. A clip of all NaN samples encodes to a silent WAV, so
//! [`is_audible`] makes that an error and the window falls back.

pub mod kokoro;
/// WebKitGTK cannot play a clip well; every other webview can. See
/// [`HOST_PLAYS_AUDIO`].
#[cfg(feature = "playback")]
pub mod play;
pub mod vits;
pub mod wav;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use serde::Serialize;

use crate::specs::{CANTONESE_VITS, KOKORO};
use kokoro::{Kokoro, KokoroConfig};
use sapling_models::{self as models, available_threads, ModelSpec};
use vits::{Vits, VitsConfig};

/// Directory holding every voice model, inside the host's app-data directory.
pub const TTS_DIR: &str = "tts";

/// Sentences per generate call. One, matching the worker: the app speaks a
/// phrase at a time and a longer window only costs latency on the first word.
const MAX_NUM_SENTENCES: i32 = 1;

/// Pause between sentences, matching the worker's `silenceScale`.
const SILENCE_SCALE: f32 = 0.2;

/// Speech rate baked into the model config. Per-call speed is a separate
/// argument to `create`, exactly as the browser passes it to `generate`.
const LENGTH_SCALE: f32 = 1.0;

/// Anything below this counts as silence, matching `sherpa-worker.js`.
/// `abs(NaN) > threshold` is false, so an all-`NaN` clip fails this test.
const AUDIBLE_THRESHOLD: f32 = 1e-4;

/// Whether this host plays a clip as well as making one: the `playback`
/// feature, enabled on desktop targets only. The window reads it off
/// [`TtsStatus::playback`] instead of guessing the platform.
pub const HOST_PLAYS_AUDIO: bool = cfg!(feature = "playback");

/// What `tts_status` answers. Serialized camelCase because it is read by
/// TypeScript, and the field names are `native.ts`'s `NativeTtsStatus`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsStatus {
    /// The model this host would use, for the Settings copy.
    pub model: &'static str,
    /// Every file the engine config names is present.
    pub installed: bool,
    /// Bytes the model occupies on disk; 0 while it is not installed.
    pub bytes: u64,
    /// Bytes a fresh install downloads — the pinned archive size.
    pub download_bytes: u64,
    /// Whether the engine is loaded and warm in this process.
    pub loaded: bool,
    /// Whether this host also plays the clip it makes: [`HOST_PLAYS_AUDIO`].
    pub playback: bool,
}

/// The voice: where its files live, and the engine once it has been loaded.
pub struct TtsHandle {
    /// `<app-data>/tts`.
    dir: PathBuf,
    spec: &'static ModelSpec,
    /// `None` until the first synthesis; kept for the life of the process.
    engine: Mutex<Option<Kokoro>>,
    /// Whether [`engine`](Self::engine) holds a model, readable *without* that
    /// lock — which is the only reason it exists. See the module header.
    loaded: AtomicBool,
    /// What the installed model occupies on disk, latched once every file the
    /// engine names is present.
    installed: OnceLock<u64>,
    /// Held for the length of an install, so two taps do not download twice. No
    /// reader takes it.
    installing: Mutex<()>,
    /// The independently installed and loaded Cantonese model.
    cantonese: VitsSlot,
}

struct VitsSlot {
    spec: &'static ModelSpec,
    engine: Mutex<Option<Vits>>,
    loaded: AtomicBool,
    installed: OnceLock<u64>,
    installing: Mutex<()>,
}

impl TtsHandle {
    /// A handle over the app-data directory. Touches no disk and loads
    /// nothing — a learner who never taps 🔊 pays for none of this.
    pub fn new(app_data_dir: &Path) -> TtsHandle {
        TtsHandle {
            dir: app_data_dir.join(TTS_DIR),
            spec: &KOKORO,
            engine: Mutex::new(None),
            loaded: AtomicBool::new(false),
            installed: OnceLock::new(),
            installing: Mutex::new(()),
            cantonese: VitsSlot {
                spec: &CANTONESE_VITS,
                engine: Mutex::new(None),
                loaded: AtomicBool::new(false),
                installed: OnceLock::new(),
                installing: Mutex::new(()),
            },
        }
    }

    /// Status for a named model. The no-argument method remains the Kokoro
    /// compatibility surface used by older callers and tests.
    pub fn status_for(&self, model: &str) -> Result<TtsStatus, String> {
        match model {
            "kokoro" => Ok(self.status()),
            "cantonese" => Ok(self.cantonese.status(&self.dir)),
            _ => Err(format!("unknown TTS model: {model}")),
        }
    }

    /// What Settings shows. Waits on nothing.
    pub fn status(&self) -> TtsStatus {
        let installed = self.installed_bytes();
        TtsStatus {
            model: self.spec.dir,
            installed: installed.is_some(),
            bytes: installed.unwrap_or(0),
            download_bytes: self.spec.bytes,
            // Relaxed: nothing is published through this flag.
            loaded: self.loaded.load(Ordering::Relaxed),
            playback: HOST_PLAYS_AUDIO,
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
            .map_err(|_| "the previous voice-model download failed badly".to_owned())?;
        self.spec.install(&self.dir, on_progress)
    }

    pub fn install_for(
        &self,
        model: &str,
        on_progress: models::OnProgress<'_>,
    ) -> Result<(), String> {
        match model {
            "kokoro" => self.install(on_progress),
            "cantonese" => self.cantonese.install(&self.dir, on_progress),
            _ => Err(format!("unknown TTS model: {model}")),
        }
    }

    /// Synthesizes one phrase into a complete WAV file. `sid` indexes the
    /// model's voices and `speed` is a multiplier, both as the browser worker
    /// takes them. Blocking.
    pub fn synthesize(&self, text: &str, sid: i32, speed: f32) -> Result<Vec<u8>, String> {
        let mut engine = self
            .engine
            .lock()
            .map_err(|_| "the voice engine failed and cannot be reused".to_owned())?;
        if engine.is_none() {
            *engine = Some(self.load()?);
            // Published beside the engine rather than inside it, so `status`
            // can answer "warm" without waiting for this call to finish.
            self.loaded.store(true, Ordering::Relaxed);
        }
        let tts = engine.as_mut().expect("the engine was just loaded");

        let clip = tts.generate(text, sid, speed)?;

        if clip.samples.is_empty() {
            return Err("the model produced no samples".to_owned());
        }
        if !is_audible(&clip.samples) {
            return Err("the model produced silence (all-zero or NaN samples)".to_owned());
        }
        Ok(wav::encode_wav(&clip.samples, clip.sample_rate))
    }

    pub fn synthesize_for(
        &self,
        model: &str,
        text: &str,
        sid: i32,
        speed: f32,
    ) -> Result<Vec<u8>, String> {
        match model {
            "kokoro" => self.synthesize(text, sid, speed),
            "cantonese" => self.cantonese.synthesize(&self.dir, text, sid, speed),
            _ => Err(format!("unknown TTS model: {model}")),
        }
    }

    /// Builds the engine over the installed files. No install lock: the live
    /// path is a whole model or nothing (`sapling_models`). The config mirrors
    /// `sherpa-worker.js`'s `TTS_CONFIG`, so a phrase sounds the same on both
    /// hosts.
    fn load(&self) -> Result<Kokoro, String> {
        if !self.spec.installed_in(&self.dir) {
            return Err("the voice model is not downloaded yet".to_owned());
        }
        let dir = self.spec.dir_in(&self.dir);
        let path = |file: &str| dir.join(file).to_string_lossy().into_owned();

        Kokoro::load(&KokoroConfig {
            model: path("model.onnx"),
            voices: path("voices.bin"),
            tokens: path("tokens.txt"),
            data_dir: path("espeak-ng-data"),
            // Newer sherpa-onnx ignores this; the archive ships it either way.
            dict_dir: path("dict"),
            lexicon: format!("{},{}", path("lexicon-us-en.txt"), path("lexicon-zh.txt")),
            rule_fsts: format!("{},{}", path("date-zh.fst"), path("number-zh.fst")),
            // All cores on a desktop, capped on a phone.
            num_threads: available_threads(),
            length_scale: LENGTH_SCALE,
            max_num_sentences: MAX_NUM_SENTENCES,
            silence_scale: SILENCE_SCALE,
        })
    }
}

impl VitsSlot {
    fn installed_bytes(&self, models_dir: &Path) -> Option<u64> {
        if let Some(bytes) = self.installed.get() {
            return Some(*bytes);
        }
        if !self.spec.installed_in(models_dir) {
            return None;
        }
        Some(
            *self
                .installed
                .get_or_init(|| self.spec.bytes_in(models_dir)),
        )
    }

    fn status(&self, models_dir: &Path) -> TtsStatus {
        let installed = self.installed_bytes(models_dir);
        TtsStatus {
            model: self.spec.dir,
            installed: installed.is_some(),
            bytes: installed.unwrap_or(0),
            download_bytes: self.spec.bytes,
            loaded: self.loaded.load(Ordering::Relaxed),
            playback: HOST_PLAYS_AUDIO,
        }
    }

    fn install(
        &self,
        models_dir: &Path,
        on_progress: models::OnProgress<'_>,
    ) -> Result<(), String> {
        let _guard = self
            .installing
            .lock()
            .map_err(|_| "the previous voice-model download failed badly".to_owned())?;
        self.spec.install(models_dir, on_progress)
    }

    fn synthesize(
        &self,
        models_dir: &Path,
        text: &str,
        sid: i32,
        speed: f32,
    ) -> Result<Vec<u8>, String> {
        let mut engine = self
            .engine
            .lock()
            .map_err(|_| "the voice engine failed and cannot be reused".to_owned())?;
        if engine.is_none() {
            if !self.spec.installed_in(models_dir) {
                return Err("the voice model is not downloaded yet".to_owned());
            }
            let dir = self.spec.dir_in(models_dir);
            let path = |file: &str| dir.join(file).to_string_lossy().into_owned();
            *engine = Some(Vits::load(&VitsConfig {
                model: path("vits-cantonese-hf-xiaomaiiwn.onnx"),
                tokens: path("tokens.txt"),
                lexicon: path("lexicon.txt"),
                rule_fsts: path("rule.fst"),
                num_threads: available_threads(),
                max_num_sentences: MAX_NUM_SENTENCES,
                silence_scale: SILENCE_SCALE,
            })?);
            self.loaded.store(true, Ordering::Relaxed);
        }

        let clip = engine
            .as_mut()
            .expect("the engine was just loaded")
            .generate(text, sid, speed)?;
        if clip.samples.is_empty() {
            return Err("the model produced no samples".to_owned());
        }
        if !is_audible(&clip.samples) {
            return Err("the model produced silence (all-zero or NaN samples)".to_owned());
        }
        Ok(wav::encode_wav(&clip.samples, clip.sample_rate))
    }
}

/// Whether a clip carries any signal at all. One pass with an early exit, and
/// NaN-safe by construction — see the module note.
fn is_audible(samples: &[f32]) -> bool {
    samples.iter().any(|s| s.abs() > AUDIBLE_THRESHOLD)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn silence_and_nan_both_fail_the_audible_check() {
        assert!(!is_audible(&[]));
        assert!(!is_audible(&[0.0, 0.0, 0.0]));
        assert!(!is_audible(&[f32::NAN; 8]), "sherpa-onnx#2236's shape");
        assert!(!is_audible(&[1e-5, -1e-5]), "below the threshold");
        assert!(is_audible(&[0.0, 0.0, 0.2]));
        assert!(is_audible(&[-0.5]));
    }

    #[test]
    fn a_handle_over_an_empty_directory_reports_nothing_installed() {
        let status = TtsHandle::new(Path::new("/nonexistent/sapling")).status();

        assert!(!status.installed);
        assert!(!status.loaded);
        assert_eq!(status.bytes, 0);
        assert_eq!(status.download_bytes, KOKORO.bytes);
        assert_eq!(status.model, KOKORO.dir);
        // What the window branches its player on, and it is what was compiled
        // rather than anything this handle discovered.
        assert_eq!(status.playback, cfg!(feature = "playback"));
    }

    #[test]
    fn cantonese_status_selects_its_own_model_spec() {
        let handle = TtsHandle::new(Path::new("/nonexistent/sapling"));
        let status = handle.status_for("cantonese").unwrap();

        assert_eq!(status.model, CANTONESE_VITS.dir);
        assert_eq!(status.download_bytes, CANTONESE_VITS.bytes);
        assert!(!status.installed);
        assert!(!status.loaded);
    }

    #[test]
    fn synthesis_without_a_model_is_an_error_and_not_a_crash() {
        let handle = TtsHandle::new(Path::new("/nonexistent/sapling"));

        let failure = handle.synthesize("你好", 3, 1.0).unwrap_err();
        assert!(failure.contains("not downloaded"), "{failure}");
        assert!(!handle.status().loaded, "a load that failed is not warm");
    }

    #[test]
    fn status_answers_while_a_synthesis_holds_the_engine() {
        let handle = TtsHandle::new(Path::new("/nonexistent/sapling"));
        // The lock `synthesize` holds; if `status` took it too, this test would
        // hang.
        let engine = handle.engine.lock().expect("the engine lock is free");

        let status = handle.status();

        assert!(!status.loaded);
        assert!(!status.installed);
        drop(engine);
    }

    #[test]
    fn the_installed_answer_is_measured_once_and_then_kept() {
        let root = fake_model("latched");
        let handle = TtsHandle::new(&root);

        let first = handle.status();
        assert!(first.installed);
        assert_eq!(first.bytes, KOKORO.files.len() as u64, "one byte per file");

        // Latched: the tree is not walked again.
        fs::remove_dir_all(&root).unwrap();
        let second = handle.status();
        assert!(second.installed);
        assert_eq!(second.bytes, first.bytes);

        // A handle that never saw it, though, reports what is on disk now.
        assert!(!TtsHandle::new(&root).status().installed);
    }

    #[test]
    fn status_does_not_wait_for_an_install_to_finish() {
        let root = fake_model("installing");
        let handle = TtsHandle::new(&root);
        // What `install` holds while it unpacks. `status` must not wait for it.
        let installing = handle.installing.lock().expect("the install lock is free");

        let status = handle.status();

        assert!(
            status.installed,
            "the live path is a model or it is nothing"
        );
        assert_eq!(status.bytes, KOKORO.files.len() as u64);

        drop(installing);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_tree_that_is_still_unpacking_is_neither_installed_nor_loadable() {
        let root = temp_root("unpacking");
        let models = root.join(TTS_DIR);
        // What `unpack` is writing while it runs. Loading a partial
        // `espeak-ng-data` would end the process.
        write_model(&KOKORO.staging_in(&models), &KOKORO.files[1..]);
        let handle = TtsHandle::new(&root);

        assert!(!handle.status().installed, "a staging tree is not a model");
        // `.err()` rather than `expect_err`, because a loaded `Kokoro` has no
        // `Debug` and this call cannot return one anyway.
        let failure = handle.load().err().expect("there is no model to load");
        assert!(failure.contains("not downloaded"), "{failure}");

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn committing_a_staged_tree_publishes_it_and_takes_the_staging_away() {
        let root = temp_root("staged");
        let models = root.join(TTS_DIR);
        let staging = KOKORO.staging_in(&models);
        write_model(&staging, KOKORO.files);
        let handle = TtsHandle::new(&root);
        assert!(
            !handle.status().installed,
            "not until it is moved into place"
        );

        KOKORO.commit_staged(&staging, &models).unwrap();

        let status = handle.status();
        assert!(status.installed, "the rename is the whole install");
        assert_eq!(status.bytes, KOKORO.files.len() as u64, "one byte per file");
        assert!(!staging.exists(), "and the staging tree is gone");

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn an_incomplete_staging_tree_never_reaches_the_live_path() {
        let root = temp_root("incomplete");
        let models = root.join(TTS_DIR);
        let staging = KOKORO.staging_in(&models);
        write_model(&staging, &KOKORO.files[1..]);

        let failure = KOKORO
            .commit_staged(&staging, &models)
            .expect_err("an archive short of a file is a failed install");

        assert!(failure.contains("missing files"), "{failure}");
        assert!(!KOKORO.dir_in(&models).exists(), "nothing was published");
        assert!(!TtsHandle::new(&root).status().installed);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_next_install_sweeps_the_last_one_s_remains() {
        let root = fake_model("leftover");
        let models = root.join(TTS_DIR);
        let staging = KOKORO.staging_in(&models);
        // What a crash mid-unpack leaves; the next install sweeps it even when
        // the model is already here.
        write_model(&staging, &KOKORO.files[1..]);
        let handle = TtsHandle::new(&root);

        handle.install(&|_, _, _| {}).unwrap();

        assert!(!staging.exists(), "the remains are swept");
        assert!(handle.status().installed, "and the model is untouched");

        fs::remove_dir_all(&root).unwrap();
    }

    /// An app-data directory whose model is complete: every file the engine
    /// names, one byte each, nested directories included.
    fn fake_model(name: &str) -> PathBuf {
        let root = temp_root(name);
        write_model(&root.join(TTS_DIR), KOKORO.files);
        root
    }

    /// An empty directory of this test's own, standing in for app-data.
    fn temp_root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "sapling-tts-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&root);
        root
    }

    /// Writes a model tree under `models_dir`, one byte per file.
    fn write_model(models_dir: &Path, files: &[&str]) {
        let dir = KOKORO.dir_in(models_dir);
        for file in files {
            let path = dir.join(file);
            fs::create_dir_all(path.parent().expect("every entry has a parent")).unwrap();
            fs::write(path, b"x").unwrap();
        }
    }
}
