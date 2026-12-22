//! Float32 PCM to a mono 16-bit WAV file, the container a clip crosses the IPC
//! and is cached in. `hound` writes the header; the sample conversion is ours,
//! and need not match `src/lib/tts/wav.ts` byte for byte.

use std::io::Cursor;

/// Bytes before the samples start: `hound` writes the plain 16-byte `fmt `
/// chunk.
pub const HEADER_BYTES: usize = 44;

/// Encodes mono `samples` as a 16-bit PCM WAV file.
pub fn encode_wav(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let spec = hound::WavSpec {
        channels: 1,
        // A rate of 0 makes the file undecodable.
        sample_rate: sample_rate.max(1),
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };

    let mut out = Vec::with_capacity(HEADER_BYTES + samples.len() * 2);
    // Writing to a `Vec` under a constant spec cannot fail.
    let mut writer = hound::WavWriter::new(Cursor::new(&mut out), spec)
        .expect("a mono 16-bit PCM spec is one hound accepts");
    for &sample in samples {
        writer
            .write_sample(to_i16(sample))
            .expect("writing to a Vec cannot fail");
    }
    writer.finalize().expect("writing to a Vec cannot fail");

    out
}

/// Clamped rather than wrapped, since an overflow is a burst of noise; a
/// non-finite sample becomes silence. ±1 maps to ±32767.
fn to_i16(sample: f32) -> i16 {
    if sample.is_nan() {
        return 0;
    }
    (sample.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u32_at(bytes: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
    }

    fn u16_at(bytes: &[u8], offset: usize) -> u16 {
        u16::from_le_bytes(bytes[offset..offset + 2].try_into().unwrap())
    }

    fn i16_at(bytes: &[u8], index: usize) -> i16 {
        let offset = HEADER_BYTES + index * 2;
        i16::from_le_bytes(bytes[offset..offset + 2].try_into().unwrap())
    }

    #[test]
    fn writes_a_riff_header_that_describes_the_samples() {
        let wav = encode_wav(&[0.0; 10], 24000);

        // This is also what pins `HEADER_BYTES`: the `data` chunk starting at
        // 36 means hound wrote the plain 16-byte `fmt ` chunk and no other.
        assert_eq!(wav.len(), HEADER_BYTES + 20);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(u32_at(&wav, 4), wav.len() as u32 - 8);
        assert_eq!(u32_at(&wav, 16), 16, "PCM fmt chunk length");
        assert_eq!(u16_at(&wav, 20), 1, "format 1 = PCM");
        assert_eq!(u16_at(&wav, 22), 1, "mono");
        assert_eq!(u32_at(&wav, 24), 24000, "sample rate");
        assert_eq!(u32_at(&wav, 28), 48000, "byte rate");
        assert_eq!(u16_at(&wav, 32), 2, "block align");
        assert_eq!(u16_at(&wav, 34), 16, "bits per sample");
        assert_eq!(u32_at(&wav, 40), 20, "data chunk length");
    }

    #[test]
    fn scales_the_full_range_symmetrically() {
        let wav = encode_wav(&[0.0, 1.0, -1.0, 0.5, -0.5], 24000);

        assert_eq!(i16_at(&wav, 0), 0);
        assert_eq!(i16_at(&wav, 1), 32767);
        assert_eq!(i16_at(&wav, 2), -32767);
        // Rust's `round` takes a half away from zero, unlike JavaScript's.
        assert_eq!(i16_at(&wav, 3), 16384);
        assert_eq!(i16_at(&wav, 4), -16384);
    }

    #[test]
    fn clamps_instead_of_wrapping() {
        let wav = encode_wav(&[9.0, -9.0, f32::NAN, f32::INFINITY], 24000);

        assert_eq!(i16_at(&wav, 0), 32767);
        assert_eq!(i16_at(&wav, 1), -32767);
        assert_eq!(i16_at(&wav, 2), 0, "NaN is silence, never a random integer");
        assert_eq!(i16_at(&wav, 3), 32767);
    }

    #[test]
    fn an_empty_clip_is_a_valid_header_with_no_data() {
        let wav = encode_wav(&[], 24000);

        assert_eq!(wav.len(), HEADER_BYTES);
        assert_eq!(u32_at(&wav, 40), 0);
        assert_eq!(u32_at(&wav, 4), 36);
    }

    #[test]
    fn a_zero_sample_rate_is_never_written_to_the_header() {
        // A rate of 0 would make the file undecodable, and a clip that will not
        // decode is speech that never happens.
        let wav = encode_wav(&[0.25], 0);

        assert_eq!(u32_at(&wav, 24), 1);
        assert_eq!(u32_at(&wav, 28), 2);
    }
}
