/**
 * The worklet's Float32 quanta as the 16 kHz 16-bit mono PCM the host takes. A wrong rate fails
 * silently: the right words at the wrong speed.
 */

/** What the host's recognizer expects, and what `asr::SAMPLE_RATE` says. */
export const TARGET_SAMPLE_RATE = 16_000;

/**
 * Shorter than this and nobody said anything — a press and release, or a
 * button that bounced. Two tenths of a second is under one syllable.
 */
const MIN_UTTERANCE_SECONDS = 0.2;

/**
 * About -46 dBFS. The recognizer hears `嗯。` in silence, so a muted or dead microphone must not
 * reach it.
 */
const SILENCE_PEAK = 0.005;

export function joinChunks(chunks: readonly Float32Array[]): Float32Array {
	let length = 0;
	for (const chunk of chunks) length += chunk.length;

	const joined = new Float32Array(length);
	let at = 0;
	for (const chunk of chunks) {
		joined.set(chunk, at);
		at += chunk.length;
	}
	return joined;
}

/**
 * Resampled to 16 kHz. Downsampling averages each window: dropping samples would alias the
 * sibilants.
 */
export function resampleTo16k(samples: Float32Array, from: number): Float32Array {
	if (from === TARGET_SAMPLE_RATE || samples.length === 0 || from <= 0) return samples;

	const ratio = from / TARGET_SAMPLE_RATE;
	const length = Math.floor(samples.length / ratio);
	const out = new Float32Array(length);

	if (ratio > 1) {
		for (let i = 0; i < length; i++) {
			const start = Math.floor(i * ratio);
			const end = Math.min(samples.length, Math.floor((i + 1) * ratio));
			let sum = 0;
			for (let j = start; j < end; j++) sum += samples[j];
			out[i] = end > start ? sum / (end - start) : (samples[start] ?? 0);
		}
		return out;
	}

	for (let i = 0; i < length; i++) {
		const at = i * ratio;
		const low = Math.floor(at);
		const high = Math.min(samples.length - 1, low + 1);
		const fraction = at - low;
		out[i] = samples[low] * (1 - fraction) + samples[high] * fraction;
	}
	return out;
}

export function toPcm16(samples: Float32Array): Uint8Array {
	const bytes = new Uint8Array(samples.length * 2);
	const view = new DataView(bytes.buffer);

	for (let i = 0; i < samples.length; i++) {
		const scaled = Math.round(samples[i] * 32768);
		view.setInt16(i * 2, Math.max(-32768, Math.min(32767, scaled)), true);
	}
	return bytes;
}

export function peakOf(samples: Float32Array): number {
	let peak = 0;
	for (const sample of samples) {
		const size = Math.abs(sample);
		if (size > peak) peak = size;
	}
	return peak;
}

/**
 * One utterance as the body `asr_transcribe` takes, or `undefined` when nothing was said, which
 * is not a failure.
 */
export function frameUtterance(
	chunks: readonly Float32Array[],
	sampleRate: number
): Uint8Array | undefined {
	const samples = resampleTo16k(joinChunks(chunks), sampleRate);

	if (samples.length < MIN_UTTERANCE_SECONDS * TARGET_SAMPLE_RATE) return undefined;
	if (peakOf(samples) < SILENCE_PEAK) return undefined;

	return toPcm16(samples);
}
