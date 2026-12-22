//! The real audio device. Skips itself where there is none, and plays silence,
//! which proves the timing without making a sound. The one audible test is
//! ignored:
//!
//! ```sh
//! nix develop .#desktop -c cargo test -p sapling-speech --features playback
//! --test playback -- --ignored --nocapture
//! ```

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use sapling_speech::tts::play::{PlayerHandle, NO_OUTPUT_DEVICE};
use sapling_speech::tts::wav::encode_wav;

/// The rate the voice synthesizes at, so the test plays what the app plays.
const SAMPLE_RATE: u32 = 24000;

/// Quiet enough that the one audible test is not an event in the room either.
const AMPLITUDE: f32 = 0.1;

/// How many samples `millis` is at [`SAMPLE_RATE`] — the length is what the
/// timing assertions are about, so both clip makers count it the same way.
fn sample_count(millis: u64) -> usize {
    (SAMPLE_RATE as u64 * millis / 1000) as usize
}

/// `millis` of silence, as a complete WAV file.
fn silence(millis: u64) -> Vec<u8> {
    encode_wav(&vec![0.0; sample_count(millis)], SAMPLE_RATE)
}

/// The same file with a 440 Hz sine in it, for the one test that is meant to be
/// heard. Nothing but the amplitude differs, so it exercises the same path.
fn tone(millis: u64) -> Vec<u8> {
    let samples: Vec<f32> = (0..sample_count(millis))
        .map(|n| {
            let seconds = n as f32 / SAMPLE_RATE as f32;
            (seconds * 440.0 * std::f32::consts::TAU).sin() * AMPLITUDE
        })
        .collect();
    encode_wav(&samples, SAMPLE_RATE)
}

/// A handle that has proved it can open the default device, by playing a very
/// short silent clip, or `None`.
fn opened_handle() -> Option<PlayerHandle> {
    let handle = PlayerHandle::new();
    match handle.play(&silence(20)) {
        Ok(()) => Some(handle),
        Err(error) if error.starts_with(NO_OUTPUT_DEVICE) => {
            eprintln!("skipping: {error}");
            None
        }
        Err(error) => panic!("the probe clip should have played: {error}"),
    }
}

#[test]
fn the_default_device_opens_and_a_clip_plays_for_as_long_as_it_lasts() {
    let Some(handle) = opened_handle() else {
        return;
    };

    let started = Instant::now();
    handle.play(&silence(100)).expect("a 100 ms clip plays");
    let elapsed = started.elapsed();

    eprintln!("a 100 ms clip returned after {elapsed:?}");
    assert!(
        elapsed >= Duration::from_millis(60),
        "returned after {elapsed:?} — that is not long enough to have played the clip"
    );
    // The floor is the clip; the ceiling is the clip plus the poll interval
    // plus whatever the device buffers, with room for a loaded machine.
    assert!(
        elapsed < Duration::from_millis(700),
        "returned after {elapsed:?} — playback is not what it waited for"
    );
}

#[test]
fn stopping_cuts_the_clip_short_and_the_play_call_returns() {
    let Some(handle) = opened_handle() else {
        return;
    };
    let handle = Arc::new(handle);

    let playing = Arc::clone(&handle);
    let started = Instant::now();
    let clip = thread::spawn(move || {
        playing
            .play(&silence(3000))
            .expect("a three-second clip plays");
        started.elapsed()
    });

    thread::sleep(Duration::from_millis(150));
    handle.stop();

    let elapsed = clip.join().expect("the play call returns");
    eprintln!("a stopped 3 s clip returned after {elapsed:?}");
    assert!(
        elapsed < Duration::from_millis(1500),
        "returned after {elapsed:?} — the stop did not cut it off"
    );
}

#[test]
fn a_second_clip_cuts_off_the_first_and_both_calls_return() {
    let Some(handle) = opened_handle() else {
        return;
    };
    let handle = Arc::new(handle);

    let interrupted = Arc::clone(&handle);
    let started = Instant::now();
    let first = thread::spawn(move || {
        interrupted
            .play(&silence(3000))
            .expect("the first clip plays");
        started.elapsed()
    });

    thread::sleep(Duration::from_millis(150));
    handle.play(&silence(100)).expect("the second clip plays");
    let second = started.elapsed();

    let first = first.join().expect("the interrupted call returns");
    eprintln!("the first clip returned after {first:?}, the second after {second:?}");
    assert!(
        first < Duration::from_millis(1500),
        "the first clip returned after {first:?} — it was not cut off"
    );
    assert!(
        first <= second,
        "the interrupted call must not outlive the clip that interrupted it"
    );
}

/// Silence proves the timing; only a tone proves the sound comes out.
#[test]
#[ignore = "plays an audible tone"]
fn a_tone_actually_reaches_the_speakers() {
    let Some(handle) = opened_handle() else {
        return;
    };

    let started = Instant::now();
    handle.play(&tone(500)).expect("an audible clip plays");
    let elapsed = started.elapsed();

    eprintln!("a 500 ms tone returned after {elapsed:?} — that was the audible one");
    assert!(
        elapsed >= Duration::from_millis(400),
        "returned after {elapsed:?} — that is not long enough to have played the clip"
    );
}

/// A clip the host will not play is an error, with a device or without one.
#[test]
fn a_refused_clip_is_an_error_everywhere() {
    let handle = PlayerHandle::new();

    let failure = handle.play(b"RIFFnope").unwrap_err();

    assert!(!failure.starts_with(NO_OUTPUT_DEVICE), "{failure}");
    assert!(failure.contains("not a WAV file"), "{failure}");
}

/// What Tauri manages must be `Send + Sync + 'static`.
#[test]
fn the_handle_can_be_shared_across_threads() {
    fn shareable<T: Send + Sync + 'static>() {}
    shareable::<PlayerHandle>();
}
