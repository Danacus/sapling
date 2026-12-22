//! Pinned model files on a native host: download, verify, unpack, publish by
//! one rename.
//!
//! A rename because an engine may load while an install runs, and sherpa-onnx
//! over a half-written `espeak-ng-data` calls `exit(-1)` instead of failing:
//! the live path is only ever absent or whole, so no reader needs a lock.

#![forbid(unsafe_code)]

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// One pinned model archive, and what it must unpack to.
pub struct ModelSpec {
    /// The directory the archive contains, which is also the model's name in
    /// progress keys and `status`.
    pub dir: &'static str,
    /// Download URL, pinned to an immutable release asset.
    pub url: &'static str,
    /// Exact size of the archive. A mismatch is a truncated or wrong download.
    pub bytes: u64,
    /// Sha256 of the archive, lowercase hex.
    pub sha256: &'static str,
    /// Files the engine config names, which must exist under `dir` for the
    /// model to be usable.
    pub files: &'static [&'static str],
}

/// How often the download reports. Every chunk would be thousands of events
/// across an IPC boundary for a bar that is 400 pixels wide.
const PROGRESS_STEP_BYTES: u64 = 4 * 1024 * 1024;

/// A phone's cores are not alike: a session split across all of them runs at
/// the pace of the slow ones. Four is the usual fast cluster.
const MOBILE_MAX_THREADS: usize = 4;

/// A step name, bytes so far, bytes expected: the fields `sherpa.ts` emits.
pub type OnProgress<'a> = &'a (dyn Fn(&str, u64, u64) + Send + Sync);

/// Cores to give ONNX, never fewer than one and never more than a phone should
/// spend (see [`MOBILE_MAX_THREADS`]).
pub fn available_threads() -> i32 {
    // Tauri's `desktop` cfg alias, spelled out: this crate is not built by
    // `tauri_build` and cannot see it.
    let ceiling = if cfg!(not(any(target_os = "android", target_os = "ios"))) {
        usize::MAX
    } else {
        MOBILE_MAX_THREADS
    };
    std::thread::available_parallelism()
        .map(|cores| cores.get().min(ceiling).min(i32::MAX as usize) as i32)
        .unwrap_or(1)
}

impl ModelSpec {
    /// Where this model lives under the app's directory for its kind
    /// (`<app-data>/tts`, `<app-data>/asr`).
    pub fn dir_in(&self, models_dir: &Path) -> PathBuf {
        models_dir.join(self.dir)
    }

    /// Where an install assembles the model: a sibling of
    /// [`dir_in`](Self::dir_in), so publishing is a rename, under one fixed
    /// name, so the next run finds a crashed one's leftovers.
    pub fn staging_in(&self, models_dir: &Path) -> PathBuf {
        models_dir.join(format!("{}.partial", self.dir))
    }

    /// Whether every file the engine config names is present.
    pub fn installed_in(&self, models_dir: &Path) -> bool {
        let dir = self.dir_in(models_dir);
        self.files.iter().all(|file| dir.join(file).is_file())
    }

    /// Bytes the whole model tree occupies on disk; 0 when nothing is there.
    pub fn bytes_in(&self, models_dir: &Path) -> u64 {
        directory_bytes(&self.dir_in(models_dir))
    }

    /// Progress key for the download half. `$lib/tasks/kinds/model-download`
    /// keys its bar on exactly these strings.
    pub fn download_step(&self) -> String {
        format!("{}.tar.bz2", self.dir)
    }

    /// Progress key for the extraction half, whose total is the archive size
    /// too.
    pub fn extract_step(&self) -> String {
        format!("{} (unpacking)", self.dir)
    }

    /// Downloads, verifies and unpacks the model into `models_dir`. An
    /// installed model returns at once, having reported one completed step.
    pub fn install(&self, models_dir: &Path, on_progress: OnProgress<'_>) -> Result<(), String> {
        let archive = models_dir.join(format!("{}.tar.bz2.part", self.dir));
        let staging = self.staging_in(models_dir);
        // An interrupted run's leftovers are never resumed, and are swept even
        // when the model is already installed.
        let _ = fs::remove_file(&archive);
        let _ = fs::remove_dir_all(&staging);

        if self.installed_in(models_dir) {
            on_progress(&self.download_step(), self.bytes, self.bytes);
            on_progress(&self.extract_step(), self.bytes, self.bytes);
            return Ok(());
        }

        fs::create_dir_all(models_dir)
            .map_err(|e| format!("could not create {}: {e}", models_dir.display()))?;

        self.download(&archive, on_progress)
            .and_then(|_| self.unpack(&archive, &staging, on_progress))
            .and_then(|_| self.commit_staged(&staging, models_dir))
            .inspect_err(|_| {
                // Nothing half-finished survives a failure.
                let _ = fs::remove_file(&archive);
                let _ = fs::remove_dir_all(&staging);
            })?;

        fs::remove_file(&archive)
            .map_err(|e| format!("could not remove {}: {e}", archive.display()))
    }

    /// Streams the archive to `archive`, hashing as it goes.
    fn download(&self, archive: &Path, on_progress: OnProgress<'_>) -> Result<(), String> {
        fetch(
            self.url,
            self.bytes,
            self.sha256,
            &self.download_step(),
            archive,
            on_progress,
        )
    }

    /// Unpacks the verified archive into `staging`, never the live directory.
    fn unpack(
        &self,
        archive: &Path,
        staging: &Path,
        on_progress: OnProgress<'_>,
    ) -> Result<(), String> {
        let step = self.extract_step();
        on_progress(&step, 0, self.bytes);
        // A previous attempt's remains would make `unpack` fail on a file it
        // cannot overwrite, and a stale entry would survive into the new model.
        let _ = fs::remove_dir_all(staging);
        fs::create_dir_all(staging)
            .map_err(|e| format!("could not create {}: {e}", staging.display()))?;

        let file = File::open(archive)
            .map_err(|e| format!("could not read {}: {e}", archive.display()))?;
        // Progress is measured on the *compressed* side, which is the only
        // total we know before we start: the archive's own pinned size.
        let counted = CountingReader {
            inner: file,
            read: 0,
            reported: 0,
            total: self.bytes,
            step: &step,
            on_progress,
        };
        let decoder = bzip2::read::BzDecoder::new(counted);
        tar::Archive::new(decoder)
            .unpack(staging)
            .map_err(|e| format!("could not unpack {}.tar.bz2: {e}", self.dir))?;
        on_progress(&step, self.bytes, self.bytes);
        Ok(())
    }

    /// Publishes a finished staging tree in a single rename, after checking it
    /// holds every file the engine names. Whatever was at the live path is not
    /// a complete model, or [`install`](Self::install) would have returned
    /// early.
    pub fn commit_staged(&self, staging: &Path, models_dir: &Path) -> Result<(), String> {
        if !self.installed_in(staging) {
            return Err(format!("{} unpacked but is missing files", self.dir));
        }

        let live = self.dir_in(models_dir);
        let _ = fs::remove_dir_all(&live);
        fs::rename(self.dir_in(staging), &live)
            .map_err(|e| format!("could not move {} into place: {e}", live.display()))?;
        // The archive's top-level directory has moved out; anything else it
        // carried has not, and is not part of the model.
        let _ = fs::remove_dir_all(staging);
        Ok(())
    }
}

/// One pinned file that is used as it is downloaded — an ONNX model, a
/// dictionary — where there is no archive to unpack.
pub struct ModelFile {
    /// Its name on disk, unique within its directory, and its progress key.
    pub name: &'static str,
    pub url: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
}

impl ModelFile {
    pub fn path_in(&self, dir: &Path) -> PathBuf {
        dir.join(self.name)
    }

    /// Present at its pinned size. The rename below is what makes size enough.
    pub fn installed_in(&self, dir: &Path) -> bool {
        fs::metadata(self.path_in(dir)).is_ok_and(|meta| meta.len() == self.bytes)
    }

    /// Downloads and verifies the file into `<name>.part`, then renames it into
    /// place, so the live path is only ever absent or whole. Idempotent.
    pub fn install(&self, dir: &Path, on_progress: OnProgress<'_>) -> Result<PathBuf, String> {
        let live = self.path_in(dir);
        if self.installed_in(dir) {
            on_progress(self.name, self.bytes, self.bytes);
            return Ok(live);
        }
        fs::create_dir_all(dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
        let part = dir.join(format!("{}.part", self.name));
        fetch(
            self.url,
            self.bytes,
            self.sha256,
            self.name,
            &part,
            on_progress,
        )
        .and_then(|_| {
            fs::rename(&part, &live)
                .map_err(|e| format!("could not move {} into place: {e}", live.display()))
        })
        .inspect_err(|_| {
            let _ = fs::remove_file(&part);
        })?;
        Ok(live)
    }
}

/// Streams `url` to `dest`, failing on the first byte past `bytes` and on a
/// size or sha256 that does not match the pin.
fn fetch(
    url: &str,
    bytes: u64,
    sha256: &str,
    step: &str,
    dest: &Path,
    on_progress: OnProgress<'_>,
) -> Result<(), String> {
    on_progress(step, 0, bytes);

    let mut response = ureq::get(url)
        .call()
        .map_err(|e| format!("could not reach {url}: {e}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("{url}: HTTP {}", status.as_u16()));
    }

    let mut body = response.body_mut().as_reader();
    let mut file =
        File::create(dest).map_err(|e| format!("could not create {}: {e}", dest.display()))?;

    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 256 * 1024];
    let mut loaded: u64 = 0;
    let mut reported: u64 = 0;

    loop {
        let read = body
            .read(&mut buffer)
            .map_err(|e| format!("the download stopped early: {e}"))?;
        if read == 0 {
            break;
        }
        let chunk = &buffer[..read];
        // Fail on the first byte past the pin rather than after another
        // 300 MB of someone else's file.
        loaded += read as u64;
        if loaded > bytes {
            return Err(format!("{step} is larger than the expected {bytes} bytes"));
        }
        hasher.update(chunk);
        file.write_all(chunk)
            .map_err(|e| format!("could not write {}: {e}", dest.display()))?;
        if loaded - reported >= PROGRESS_STEP_BYTES {
            reported = loaded;
            on_progress(step, loaded, bytes);
        }
    }

    file.flush()
        .map_err(|e| format!("could not write {}: {e}", dest.display()))?;
    on_progress(step, loaded, bytes);

    if loaded != bytes {
        return Err(format!("{step}: expected {bytes} bytes, got {loaded}"));
    }
    let digest = hex(&hasher.finalize());
    if digest != sha256 {
        return Err(format!("{step}: expected sha256 {sha256}, got {digest}"));
    }
    Ok(())
}

/// A `Read` that reports how far through the archive it is.
struct CountingReader<'a, R: Read> {
    inner: R,
    read: u64,
    reported: u64,
    total: u64,
    step: &'a str,
    on_progress: OnProgress<'a>,
}

impl<R: Read> Read for CountingReader<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.inner.read(buffer)?;
        self.read += read as u64;
        if self.read - self.reported >= PROGRESS_STEP_BYTES {
            self.reported = self.read;
            (self.on_progress)(self.step, self.read.min(self.total), self.total);
        }
        Ok(read)
    }
}

/// Total size of every regular file under `dir`, or 0 if it is not there.
fn directory_bytes(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => directory_bytes(&entry.path()),
            Ok(kind) if kind.is_file() => entry.metadata().map(|meta| meta.len()).unwrap_or(0),
            _ => 0,
        })
        .sum()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In the shape of a real spec, nested paths included, and pointing at
    /// nothing.
    const FIXTURE: ModelSpec = ModelSpec {
        dir: "fixture-model",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/fixture-model.tar.bz2",
        bytes: 1,
        sha256: "0000000000000000000000000000000000000000000000000000000000000000",
        files: &["model.onnx", "tokens.txt", "espeak-ng-data/phontab"],
    };

    #[test]
    fn the_two_progress_keys_of_one_model_are_distinct_and_named_after_it() {
        assert_eq!(FIXTURE.download_step(), "fixture-model.tar.bz2");
        assert_eq!(FIXTURE.extract_step(), "fixture-model (unpacking)");
    }

    #[test]
    fn an_absent_model_is_neither_installed_nor_counted() {
        let missing = Path::new("/nonexistent/sapling-models");

        assert!(!FIXTURE.installed_in(missing));
        assert_eq!(FIXTURE.bytes_in(missing), 0);
    }

    #[test]
    fn a_directory_missing_one_file_is_not_installed() {
        let root = std::env::temp_dir().join(format!("sapling-models-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let dir = FIXTURE.dir_in(&root);
        // Every file but the first, each one byte, nested directories included —
        // the list carries paths, not names.
        for file in FIXTURE.files.iter().skip(1) {
            let path = dir.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"x").unwrap();
        }

        assert!(!FIXTURE.installed_in(&root), "model.onnx is missing");

        fs::write(dir.join(FIXTURE.files[0]), b"xyz").unwrap();
        assert!(FIXTURE.installed_in(&root));
        assert_eq!(
            FIXTURE.bytes_in(&root),
            FIXTURE.files.len() as u64 + 2,
            "one 3-byte file and the rest one byte each"
        );

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_single_file_is_installed_only_at_its_pinned_size() {
        let file = ModelFile {
            name: "fixture.onnx",
            url: "https://example.invalid/fixture.onnx",
            bytes: 3,
            sha256: "0000000000000000000000000000000000000000000000000000000000000000",
        };
        let root = std::env::temp_dir().join(format!("sapling-model-file-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();

        assert!(!file.installed_in(&root));
        fs::write(file.path_in(&root), b"xy").unwrap();
        assert!(!file.installed_in(&root), "truncated");
        fs::write(file.path_in(&root), b"xyz").unwrap();
        assert!(file.installed_in(&root));

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn there_is_always_at_least_one_thread_and_never_more_than_a_phone_should_spend() {
        let threads = available_threads();
        assert!(threads >= 1);
        if cfg!(any(target_os = "android", target_os = "ios")) {
            assert!(
                threads <= MOBILE_MAX_THREADS as i32,
                "a phone's slow cluster is not worth an ONNX thread each: {threads}"
            );
        }
    }
}
