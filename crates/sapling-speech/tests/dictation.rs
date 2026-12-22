//! Native dictation against the real model and the sentences its archive ships.
//! Skips itself unless the model is installed:
//!
//! ```sh
//! nix develop .#desktop -c cargo test -p sapling-speech --test dictation --
//! --ignored --nocapture
//! ```

mod common;

use std::path::{Path, PathBuf};
use std::time::Instant;

use common::app_data_dir;
use sapling_speech::asr::{AsrHandle, ASR_DIR, LANGUAGES, SAMPLE_RATE};
use sapling_speech::specs::SENSE_VOICE;

/// The handle and the installed model's directory, or `None` when there is no
/// model to listen with.
fn installed_handle() -> Option<(AsrHandle, PathBuf)> {
    let dir = app_data_dir()?;
    let handle = AsrHandle::new(&dir);
    let model = SENSE_VOICE.dir_in(&dir.join(ASR_DIR));
    if !handle.status().installed {
        eprintln!(
            "skipping: no dictation model under {}. Install it with \
             `cargo test -p sapling-speech --test dictation -- --ignored`.",
            model.display()
        );
        return None;
    }
    Some((handle, model))
}

/// The PCM inside a canonical 44-byte WAV. The rate is asserted, as a wrong one
/// would produce no error anywhere.
fn utterance(model_dir: &Path, language: &str) -> Vec<u8> {
    let path = model_dir.join("test_wavs").join(format!("{language}.wav"));
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));

    assert_eq!(&bytes[0..4], b"RIFF");
    assert_eq!(&bytes[8..12], b"WAVE");
    assert_eq!(
        u16::from_le_bytes(bytes[22..24].try_into().unwrap()),
        1,
        "mono"
    );
    assert_eq!(
        u16::from_le_bytes(bytes[34..36].try_into().unwrap()),
        16,
        "16-bit"
    );
    assert_eq!(
        u32::from_le_bytes(bytes[24..28].try_into().unwrap()),
        SAMPLE_RATE as u32,
        "the rate the window resamples to and the recognizer expects"
    );
    let data_bytes = u32::from_le_bytes(bytes[40..44].try_into().unwrap()) as usize;
    assert_eq!(
        bytes.len(),
        44 + data_bytes,
        "the data chunk is the rest of the file"
    );

    bytes[44..].to_vec()
}

/// Transcribes one utterance and reports how long it took against how long it
/// was — the number that decides whether this is usable on a phone.
fn heard(handle: &AsrHandle, pcm: &[u8], label: &str) -> String {
    let seconds = (pcm.len() / 2) as f32 / SAMPLE_RATE as f32;
    let started = Instant::now();
    let text = handle
        .transcribe(pcm)
        .unwrap_or_else(|e| panic!("{label}: {e}"));
    let elapsed = started.elapsed();

    eprintln!(
        "{label}: {seconds:.2}s of speech in {:.2}s ({:.1}x real time) -> {text}",
        elapsed.as_secs_f32(),
        seconds / elapsed.as_secs_f32().max(f32::EPSILON)
    );
    text
}

#[test]
fn transcribes_the_languages_the_model_claims() {
    let Some((handle, model)) = installed_handle() else {
        return;
    };

    // The first call times the load plus one utterance; the later ones decoding
    // alone.
    let mandarin = heard(
        &handle,
        &utterance(&model, "zh"),
        "zh (cold, includes load)",
    );
    assert_eq!(mandarin, "开饭时间早上9点至下午5点。");

    // By substring: the model mishears the end of this clip.
    let english = heard(&handle, &utterance(&model, "en"), "en (warm)");
    assert!(
        english.starts_with("The tribal chieftain called for the boy"),
        "en: {english}"
    );
    assert!(english.contains("50 pieces"), "en: {english}");

    // 唔, 嘅 and 呢 are Cantonese particles a Mandarin decoder would never
    // produce.
    let cantonese = heard(&handle, &utterance(&model, "yue"), "yue (warm)");
    for particle in ['唔', '嘅', '呢'] {
        assert!(cantonese.contains(particle), "yue: {cantonese}");
    }

    assert!(handle.status().loaded, "the recognizer stays warm");
}

/// Inverse text normalization is on, so a transcript has digits and
/// punctuation.
#[test]
fn the_transcript_is_punctuated_and_normalized() {
    let Some((handle, model)) = installed_handle() else {
        return;
    };

    let text = heard(&handle, &utterance(&model, "zh"), "zh (itn)");

    assert!(text.ends_with('。'), "punctuated: {text}");
    assert!(text.contains('9') && text.contains('5'), "digits: {text}");
}

/// Silence is not empty: the model answers half a second of it with `嗯。`, which
/// is why `src/lib/asr/pcm.ts` gates on the utterance's peak before sending it.
#[test]
fn silence_decodes_to_whatever_the_model_makes_of_it_and_never_fails() {
    let Some((handle, _)) = installed_handle() else {
        return;
    };

    // Half a second of digital silence, framed exactly as a real utterance is.
    let quiet = vec![0u8; SAMPLE_RATE as usize];

    let text = handle.transcribe(&quiet).expect("silence decodes");
    eprintln!("silence -> {text:?}");
    assert!(
        text.chars().count() < 8,
        "silence should not invent a sentence: {text}"
    );
}

/// Not part of the suite: puts the model on this machine.
#[test]
#[ignore = "downloads ~163 MB"]
fn installs_the_model() {
    let dir = app_data_dir().expect("a home directory");
    let handle = AsrHandle::new(&dir);

    let started = Instant::now();
    handle
        .install(&|file, loaded, total| {
            if loaded == total {
                eprintln!("{file}: {loaded} / {total} bytes");
            }
        })
        .expect("the dictation model installs");

    let status = handle.status();
    eprintln!(
        "installed {} ({} bytes on disk) in {:.1}s, covering {:?}",
        status.model,
        status.bytes,
        started.elapsed().as_secs_f32(),
        status.languages
    );
    assert!(status.installed);
    assert!(
        status.bytes > SENSE_VOICE.bytes,
        "unpacked is larger than packed"
    );
    assert_eq!(status.languages, LANGUAGES);
}

#[test]
fn cuts_a_recording_into_timed_spans() {
    let Some((handle, model)) = installed_handle() else {
        return;
    };
    if !sapling_speech::specs::SILERO_VAD.installed_in(&app_data_dir().unwrap().join(ASR_DIR)) {
        eprintln!("skipping: no voice-activity model installed");
        return;
    }
    // The Mandarin utterance is one span, and everything after it starts past
    // the gap.
    let first = utterance(&model, "zh");
    let gap = vec![0u8; SAMPLE_RATE as usize * 2 * 2];
    let pcm = [first.as_slice(), &gap, &utterance(&model, "en")].concat();

    let spans = handle.segments(&pcm).unwrap();

    assert!(spans.len() >= 2, "{spans:?}");
    assert_eq!(spans[0].text, "开饭时间早上9点至下午5点。");
    let first_ms = (first.len() / 2) as f64 * 1000.0 / SAMPLE_RATE as f64;
    assert!(spans[0].end_ms <= first_ms + 100.0, "{spans:?}");
    assert!(spans[1].start_ms > first_ms + 1000.0, "{spans:?}");
    assert!(
        spans[1].text.starts_with("The tribal chieftain"),
        "{spans:?}"
    );
    assert!(spans.iter().all(|span| span.end_ms > span.start_ms));
}
