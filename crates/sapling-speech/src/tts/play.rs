//! Playing a spoken clip, because WebKitGTK cannot: `<audio>` over a blob
//! starts about a second late, and Web Audio is noise or silence.
//!
//! One thread owns the output stream, which is `!Send` on ALSA, and opens it on
//! the first clip. The caller waits on a channel whose sending end that thread
//! holds: dropping it means the clip ended, was stopped or was replaced.

use std::error::Error;
use std::fmt;
use std::io::Cursor;
use std::num::NonZero;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::Duration;

use rodio::buffer::SamplesBuffer;
use rodio::{
    ChannelCount, Decoder, DeviceSinkBuilder, DeviceSinkError, Player, Sample, SampleRate, Source,
};

/// How a refusal for want of a device begins; `src/lib/tts/native.ts` matches
/// on it to latch its fallback for the session.
pub const NO_OUTPUT_DEVICE: &str = "no audio output device";

/// The channel is closed, which only happens once the handle is being dropped.
const CLOSED: &str = "the audio output is closed";

/// How often the thread checks whether the playing clip has ended. Polled
/// because rodio's end signal is stolen by a second `append`.
const TICK: Duration = Duration::from_millis(10);

/// Sapling's clips are mono; [`decode`] refuses anything else.
fn mono() -> ChannelCount {
    NonZero::new(1).expect("one channel is not zero channels")
}

/// One decoded clip: mono samples in rodio's own sample type, and the rate they
/// were recorded at.
pub struct Clip {
    samples: Vec<Sample>,
    sample_rate: SampleRate,
}

impl Clip {
    /// How long this clip plays for.
    pub fn duration(&self) -> Duration {
        Duration::from_secs_f64(self.samples.len() as f64 / f64::from(self.sample_rate.get()))
    }
}

impl fmt::Debug for Clip {
    /// Everything but the samples. A phrase is tens of thousands of them, and a
    /// failed assertion that prints all of them is one nobody reads.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Clip")
            .field("samples", &self.samples.len())
            .field("sample_rate", &self.sample_rate)
            .field("duration", &self.duration())
            .finish()
    }
}

/// Reads one clip: MP3 from a hosted voice, else the WAV this host writes.
fn decode(clip: &[u8]) -> Result<Clip, String> {
    // An ID3 tag, or the eleven set bits of a bare frame header.
    let mp3 =
        clip.starts_with(b"ID3") || matches!(clip, [0xFF, second, ..] if second >> 5 == 0b111);
    if mp3 {
        decode_mp3(clip)
    } else {
        decode_wav(clip)
    }
}

fn decode_mp3(mp3: &[u8]) -> Result<Clip, String> {
    let decoder = Decoder::new_mp3(Cursor::new(mp3.to_vec()))
        .map_err(|cause| format!("that clip's MP3 could not be read: {cause}"))?;
    if decoder.channels() != mono() {
        return Err(format!(
            "the host plays mono only, and that clip is {} channel(s)",
            decoder.channels()
        ));
    }
    let sample_rate = decoder.sample_rate();
    Ok(Clip {
        samples: decoder.collect(),
        sample_rate,
    })
}

/// Reads a WAV file, refusing anything but the 16-bit mono PCM `wav.rs` writes,
/// so a mismatch is an error rather than silence.
fn decode_wav(wav: &[u8]) -> Result<Clip, String> {
    let mut reader = hound::WavReader::new(Cursor::new(wav))
        .map_err(|cause| format!("that clip is not a WAV file: {cause}"))?;
    let spec = reader.spec();

    if spec.channels != 1
        || spec.bits_per_sample != 16
        || spec.sample_format != hound::SampleFormat::Int
    {
        let format = match spec.sample_format {
            hound::SampleFormat::Int => "integer",
            hound::SampleFormat::Float => "float",
        };
        return Err(format!(
            "the host plays 16-bit mono PCM only, and that clip is {} channel(s) of {}-bit {format}",
            spec.channels, spec.bits_per_sample
        ));
    }

    let sample_rate = NonZero::new(spec.sample_rate)
        .ok_or_else(|| "that clip claims a sample rate of zero".to_owned())?;

    // The inverse of `wav.rs`'s scaling to within one LSB.
    let samples = reader
        .samples::<i16>()
        .map(|sample| sample.map(|value| Sample::from(value) / 32768.0))
        .collect::<Result<Vec<Sample>, _>>()
        .map_err(|cause| format!("that clip's samples could not be read: {cause}"))?;

    Ok(Clip {
        samples,
        sample_rate,
    })
}

/// A rodio failure's whole source chain; `Display` alone stops where the useful
/// part starts.
fn because(error: &DeviceSinkError) -> String {
    let mut message = error.to_string();
    let mut cause: Option<&(dyn Error + 'static)> = error.source();
    while let Some(source) = cause {
        message.push_str(&format!(": {source}"));
        cause = source.source();
    }
    message
}

/// One instruction for the thread that owns the output stream.
enum Command {
    /// Play this clip, cutting off whatever is playing. `finished` is never
    /// sent on: dropping it wakes the caller.
    Play { clip: Clip, finished: Sender<()> },
    /// Cut off whatever is playing, and play nothing.
    Stop,
}

/// The output device: one thread, one stream, one player.
struct Output {
    /// `Option` only so [`Drop`] can close the channel before joining.
    commands: Option<Sender<Command>>,
    thread: Option<JoinHandle<()>>,
}

impl Output {
    /// Opens the default output device on a thread of its own, returning once
    /// it is open or refused.
    fn open() -> Result<Output, String> {
        let (commands, incoming) = channel::<Command>();
        let (opened, outcome) = channel::<Result<(), String>>();

        let thread = std::thread::Builder::new()
            .name("sapling-audio".to_owned())
            .spawn(move || run(&incoming, &opened))
            .map_err(|cause| {
                format!("{NO_OUTPUT_DEVICE}: could not start the audio thread: {cause}")
            })?;

        match outcome.recv() {
            Ok(Ok(())) => Ok(Output {
                commands: Some(commands),
                thread: Some(thread),
            }),
            Ok(Err(error)) => Err(error),
            Err(_) => Err(format!(
                "{NO_OUTPUT_DEVICE}: the audio thread stopped before it opened one"
            )),
        }
    }

    fn send(&self, command: Command) -> Result<(), String> {
        self.commands
            .as_ref()
            .ok_or_else(|| CLOSED.to_owned())?
            .send(command)
            .map_err(|_| CLOSED.to_owned())
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        // Closing the channel ends the loop, and joining makes the device
        // released when this returns.
        self.commands.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The owning thread's whole life: open the device, then serve the channel.
fn run(commands: &Receiver<Command>, opened: &Sender<Result<(), String>>) {
    let mut sink = match DeviceSinkBuilder::open_default_sink() {
        Ok(sink) => {
            let _ = opened.send(Ok(()));
            sink
        }
        Err(error) => {
            let _ = opened.send(Err(format!("{NO_OUTPUT_DEVICE}: {}", because(&error))));
            return;
        }
    };
    // Otherwise rodio prints a paragraph to stderr when the process ends.
    sink.log_on_drop(false);
    let player = Player::connect_new(sink.mixer());

    // The playing clip, as the sending end of its caller's channel.
    let mut playing: Option<Sender<()>> = None;

    loop {
        let next = if playing.is_some() {
            commands.recv_timeout(TICK)
        } else {
            commands.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };

        match next {
            Ok(Command::Play { clip, finished }) => {
                player.stop();
                // Dropped before the append, which blocks for a few
                // milliseconds, so the interrupted call returns now.
                drop(playing.take());
                // `append` on a stopped player flushes the queue and then
                // clears the stop, so this cuts the first clip off rather than
                // queueing.
                player.append(SamplesBuffer::new(mono(), clip.sample_rate, clip.samples));
                playing = Some(finished);
            }
            Ok(Command::Stop) => {
                player.stop();
                playing = None;
            }
            Err(RecvTimeoutError::Timeout) => {
                if player.empty() {
                    playing = None;
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

/// The process's one audio output, addressable from any thread.
pub struct PlayerHandle {
    /// `None` until the first clip; then the running output, or the reason
    /// there is none. Memoised either way — see the module header.
    output: Mutex<Option<Result<Output, String>>>,
}

impl PlayerHandle {
    /// A handle that has opened nothing. Costs one mutex.
    pub fn new() -> PlayerHandle {
        PlayerHandle {
            output: Mutex::new(None),
        }
    }

    /// Runs `use_output` against the device, opening it on first use; the lock
    /// is held across the open, so two first clips share one device.
    fn with_output<T>(
        &self,
        use_output: impl FnOnce(&Output) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut output = self.output.lock().map_err(|_| {
            // Only reachable if a panic escaped while the lock was held.
            format!("{NO_OUTPUT_DEVICE}: the audio output failed and cannot be reopened")
        })?;
        match output.get_or_insert_with(Output::open) {
            Ok(output) => use_output(output),
            Err(error) => Err(error.clone()),
        }
    }

    /// Plays one complete WAV or MP3 file, returning when it ends, is stopped or is
    /// cut off by another. Blocking.
    pub fn play(&self, clip: &[u8]) -> Result<(), String> {
        // Decoded before the device is touched, so a malformed clip is never
        // reported as a missing device and never opens one.
        let clip = decode(clip)?;

        let (finished, over) = channel::<()>();
        self.with_output(|output| output.send(Command::Play { clip, finished }))?;

        // Nothing is ever sent; the owning thread dropping its end is the
        // signal, so this returns `Err` on every path and that is the success.
        let _ = over.recv();
        Ok(())
    }

    /// Cuts off whatever is playing. Never opens the device.
    pub fn stop(&self) {
        let Ok(output) = self.output.lock() else {
            return;
        };
        if let Some(Ok(output)) = output.as_ref() {
            let _ = output.send(Command::Stop);
        }
    }
}

impl Default for PlayerHandle {
    fn default() -> PlayerHandle {
        PlayerHandle::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tts::wav::encode_wav;

    /// A WAV with the same spec `wav.rs` writes, so the two are checked against
    /// each other rather than against an assumption.
    fn ours(samples: &[f32], rate: u32) -> Vec<u8> {
        encode_wav(samples, rate)
    }

    /// The same audio in a shape this host refuses, written by `hound` directly.
    fn foreign(spec: hound::WavSpec) -> Vec<u8> {
        let mut out = Vec::new();
        let mut writer = hound::WavWriter::new(Cursor::new(&mut out), spec).expect("a valid spec");
        for _ in 0..8 {
            match spec.sample_format {
                hound::SampleFormat::Int => writer.write_sample(0i16).expect("a Vec"),
                hound::SampleFormat::Float => writer.write_sample(0.0f32).expect("a Vec"),
            }
        }
        writer.finalize().expect("a Vec");
        out
    }

    #[test]
    fn reads_back_what_this_host_wrote() {
        let clip = decode(&ours(&[0.0, 1.0, -1.0, 0.5], 24000)).expect("our own WAV decodes");

        assert_eq!(clip.sample_rate.get(), 24000);
        assert_eq!(clip.samples.len(), 4);
        assert!((clip.samples[0] - 0.0).abs() < 1e-6);
        // The round trip is symmetric to within the one LSB `decode` documents.
        assert!((clip.samples[1] - 1.0).abs() < 1e-4, "{}", clip.samples[1]);
        assert!((clip.samples[2] + 1.0).abs() < 1e-4, "{}", clip.samples[2]);
        assert!((clip.samples[3] - 0.5).abs() < 1e-4, "{}", clip.samples[3]);
    }

    #[test]
    fn reads_the_mp3_of_a_hosted_voice() {
        let clip = decode(include_bytes!("../../tests/fixtures/tone.mp3")).expect("decodes");

        assert_eq!(clip.sample_rate.get(), 24000);
        // Half a second, give or take the encoder's padding.
        let seconds = clip.duration().as_secs_f64();
        assert!((0.45..0.65).contains(&seconds), "{seconds}");
        assert!(clip.samples.iter().any(|sample| sample.abs() > 0.05));

        assert!(decode(b"ID3 and then nothing").is_err());
    }

    #[test]
    fn a_body_that_is_not_a_wav_file_is_refused() {
        let failure = decode(b"this is not audio").unwrap_err();
        assert!(failure.contains("not a WAV file"), "{failure}");

        // The likeliest real accident: an empty or truncated body.
        assert!(decode(&[]).is_err());
        assert!(decode(&ours(&[0.25], 24000)[..20]).is_err());
    }

    #[test]
    fn stereo_is_refused_rather_than_played_at_double_speed() {
        let failure = decode(&foreign(hound::WavSpec {
            channels: 2,
            sample_rate: 24000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        }))
        .unwrap_err();

        assert!(failure.contains("16-bit mono PCM only"), "{failure}");
        assert!(failure.contains("2 channel(s)"), "{failure}");
    }

    #[test]
    fn a_float_or_wider_clip_is_refused_too() {
        let float = decode(&foreign(hound::WavSpec {
            channels: 1,
            sample_rate: 24000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        }))
        .unwrap_err();
        assert!(float.contains("32-bit float"), "{float}");

        let wide = decode(&foreign(hound::WavSpec {
            channels: 1,
            sample_rate: 24000,
            bits_per_sample: 24,
            sample_format: hound::SampleFormat::Int,
        }))
        .unwrap_err();
        assert!(wide.contains("24-bit integer"), "{wide}");
    }

    #[test]
    fn a_clip_knows_how_long_it_plays_for() {
        let clip = decode(&ours(&vec![0.0; 2400], 24000)).expect("decodes");
        assert_eq!(clip.duration(), Duration::from_millis(100));
    }

    #[test]
    fn stopping_a_handle_that_never_played_opens_nothing() {
        let handle = PlayerHandle::new();

        handle.stop();

        assert!(
            handle.output.lock().expect("not poisoned").is_none(),
            "stop() must never be what opens a device"
        );
    }

    #[test]
    fn a_malformed_clip_never_opens_a_device() {
        let handle = PlayerHandle::new();

        assert!(handle.play(b"not audio").is_err());

        assert!(
            handle.output.lock().expect("not poisoned").is_none(),
            "decoding comes first, so a bad clip cannot be mistaken for a bad device"
        );
    }
}
