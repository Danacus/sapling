/** Dictation on a Tauri host: captured here, transcribed there. Imported dynamically, only there. */
import { invoke } from '@tauri-apps/api/core';

import { base } from '$app/paths';
import { withHostProgress, type DownloadProgress } from '$lib/host-progress';

import { frameUtterance, peakOf, TARGET_SAMPLE_RATE } from './pcm';
import { micErrorMessage, type DictationHandlers, type DictationSession } from './webspeech';

const WORKLET_URL = `${base}/asr/pcm-worklet.js`;

export interface NativeAsrStatus {
	model: string;
	installed: boolean;
	bytes: number;
	downloadBytes: number;
	loaded: boolean;
	languages: string[];
}

export function nativeAsrStatus(): Promise<NativeAsrStatus> {
	return invoke('asr_status');
}

/** Downloads and unpacks the model if it is missing. The first utterance loads it. */
export function installAsrModel(onProgress?: (progress: DownloadProgress) => void): Promise<void> {
	return withHostProgress('asr://model-progress', onProgress, () => invoke('asr_download'));
}

interface HeardSpan {
	startMs: number;
	endMs: number;
	text: string;
}

/** Every span of speech in a stretch of 16 kHz 16-bit mono PCM, transcribed. */
export function heardSpans(pcm: Uint8Array): Promise<HeardSpan[]> {
	return invoke('asr_segments', pcm);
}

interface Capture {
	sampleRate: number;
	/** Releases the device and hands back what it heard. */
	close(): Float32Array[];
}

function captureAvailable(): boolean {
	return (
		typeof navigator !== 'undefined' &&
		typeof navigator.mediaDevices?.getUserMedia === 'function' &&
		typeof AudioContext === 'function'
	);
}

// The console lines from here on are the only trace a phone leaves in logcat.
async function openMicrophone(context: AudioContext): Promise<Capture> {
	console.info(`[asr] asking for the microphone; context ${context.state}`);
	const stream = await navigator.mediaDevices.getUserMedia({
		audio: {
			channelCount: 1,
			echoCancellation: true,
			noiseSuppression: true,
			autoGainControl: true
		}
	});
	const stopTracks = () => stream.getTracks().forEach((track) => track.stop());

	try {
		console.info(`[asr] microphone granted; loading the worklet from ${WORKLET_URL}`);
		await context.audioWorklet.addModule(WORKLET_URL);
		console.info(`[asr] worklet loaded; context ${context.state} at ${context.sampleRate} Hz`);
		const source = context.createMediaStreamSource(stream);
		// No outputs, so nothing here ever reaches the speakers.
		const collector = new AudioWorkletNode(context, 'pcm-collector', {
			numberOfInputs: 1,
			numberOfOutputs: 0
		});
		const chunks: Float32Array[] = [];
		collector.port.onmessage = (event: MessageEvent<Float32Array>) => {
			chunks.push(event.data);
		};
		source.connect(collector);

		return {
			sampleRate: context.sampleRate,
			close(): Float32Array[] {
				collector.port.onmessage = null;
				source.disconnect();
				stopTracks();
				void context.close().catch(() => {});
				return chunks;
			}
		};
	} catch (cause) {
		stopTracks();
		throw cause;
	}
}

/**
 * Must run inside the tap: Chromium starts a context only during a gesture, and
 * one made after the permission prompt stays suspended and hears nothing.
 */
function openContext(): AudioContext {
	let context: AudioContext;
	try {
		context = new AudioContext({ sampleRate: TARGET_SAMPLE_RATE });
	} catch {
		// A browser that refuses the rate; `frameUtterance` resamples.
		context = new AudioContext();
	}
	void context.resume().catch(() => {});
	return context;
}

/** What to say of a `getUserMedia` failure, when the learner can do something about it. */
function captureErrorMessage(cause: unknown): string | undefined {
	switch (cause instanceof Error ? cause.name : '') {
		case 'NotAllowedError':
		case 'SecurityError':
			return micErrorMessage('not-allowed');
		case 'NotFoundError':
		case 'OverconstrainedError':
		case 'NotReadableError':
			return micErrorMessage('audio-capture');
		default:
			return undefined;
	}
}

/**
 * Records one utterance and transcribes it. `undefined` when this window cannot
 * record; otherwise `onEnd` fires exactly once, whatever happens.
 */
export function dictateNatively(handlers: DictationHandlers): DictationSession | undefined {
	if (!captureAvailable()) return undefined;

	const context = openContext();
	let ended = false;
	let capture: Capture | undefined;
	let requested: 'stop' | 'abort' | undefined;

	const finish = (message?: string): void => {
		if (ended) return;
		ended = true;
		handlers.onEnd(message);
	};

	const release = (): { chunks: Float32Array[]; sampleRate: number } => {
		const open = capture;
		capture = undefined;
		if (!open) return { chunks: [], sampleRate: TARGET_SAMPLE_RATE };
		return { chunks: open.close(), sampleRate: open.sampleRate };
	};

	const settle = async (): Promise<void> => {
		const { chunks, sampleRate } = release();
		const pcm = frameUtterance(chunks, sampleRate);
		if (!pcm) {
			// A suspended context, a dead worklet and a muted microphone all end here.
			const samples = chunks.reduce((total, chunk) => total + chunk.length, 0);
			const peak = chunks.reduce((loudest, chunk) => Math.max(loudest, peakOf(chunk)), 0);
			console.warn(
				`[asr] Nothing to transcribe: ${samples} samples at ${sampleRate} Hz, peak ${peak.toFixed(4)}, context ${context.state}.`
			);
			return finish();
		}
		try {
			const started = Date.now();
			const text = (await invoke<string>('asr_transcribe', pcm)).trim();
			console.info(
				`[asr] transcribed ${pcm.byteLength} bytes into ${text.length} characters in ${Date.now() - started} ms`
			);
			if (text) handlers.onTranscript(text, true);
		} catch (cause) {
			console.warn('[asr] The host could not transcribe that.', cause);
		}
		finish();
	};

	void (async () => {
		try {
			capture = await openMicrophone(context);
		} catch (cause) {
			console.warn('[asr] Could not open the microphone.', cause);
			void context.close().catch(() => {});
			return finish(captureErrorMessage(cause));
		}
		if (requested === 'stop') await settle();
		else if (requested === 'abort') release();
	})();

	return {
		stop(): void {
			if (ended) return;
			console.info(`[asr] stop pressed; microphone ${capture ? 'open' : 'still opening'}`);
			if (capture) void settle();
			else requested ??= 'stop';
		},
		abort(): void {
			if (ended) return;
			requested ??= 'abort';
			release();
			finish();
		}
	};
}
