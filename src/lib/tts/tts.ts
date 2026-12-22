import type { DownloadProgress } from '$lib/host-progress';
import { inTauri } from '$lib/platform';

import { readClip, writeClip } from './audio-store';
import { audioCacheKey, audioCacheUrl, LruCache } from './cache';
import { sherpaSupports, sherpaVoiceFor, type SherpaVoice } from './languages';
import { browserModelDownloadBytes, type TtsModelId } from './models';
import type { NativeVoiceStatus } from './native';
import {
	getTtsEngine,
	getTtsVoice,
	setTtsEngine as writeTtsEngine,
	setTtsVoice as writeTtsVoice,
	type TtsEngine,
	type TtsVoice
} from './prefs';
import { initSherpa, synthesize } from './sherpa';
import { cancelWebSpeech, speakWithWebSpeech, webSpeechAvailable } from './webspeech';

const audioCache = new LruCache<Blob>(50);

const NEURAL_SPEED = 1;

let playing: { stop: () => void } | null = null;

/** Cleared for good when the host turns out to have no audio output. */
let hostOutputWorks = true;

interface NeuralEngine {
	install(model: TtsModelId, onProgress?: (progress: DownloadProgress) => void): Promise<void>;
	synthesize(model: TtsModelId, text: string, speakerId: number, speed: number): Promise<Blob>;
}

const hostStatuses = new Map<TtsModelId, Promise<NativeVoiceStatus | undefined>>();

/** What the host says of a model, asked once; `undefined` when it was built without a voice. */
function hostVoice(model: TtsModelId): Promise<NativeVoiceStatus | undefined> {
	let status = hostStatuses.get(model);
	if (!status) {
		status = probeHostVoice(model).catch((cause) => {
			console.warn('[tts] This host has no voice of its own; the browser voice will speak.', cause);
			return undefined;
		});
		hostStatuses.set(model, status);
	}
	return status;
}

// Awaited on its own statement: a rejection inside a dynamic import's `.then` reads
// to Vite's preload helper as a chunk that failed to load, and reloads the page.
async function probeHostVoice(model: TtsModelId): Promise<NativeVoiceStatus> {
	const native = await import('./native');
	return native.nativeVoiceStatus(model);
}

async function neuralEngine(): Promise<NeuralEngine> {
	if (!inTauri()) return { install: initSherpa, synthesize };
	if (!(await hostVoice('kokoro'))) throw new Error('this host has no built-in voice');
	const native = await import('./native');
	return { install: native.installNative, synthesize: native.synthesizeNatively };
}

function modelFor(tag: string | undefined): TtsModelId {
	return sherpaVoiceFor(tag)?.model ?? 'kokoro';
}

/** What a first install downloads; 0 where there is no voice to install. */
export async function voiceDownloadBytes(tag?: string): Promise<number> {
	const model = modelFor(tag);
	if (!inTauri()) return browserModelDownloadBytes(model);
	return (await hostVoice(model))?.downloadBytes ?? 0;
}

/** How often an install's progress crosses the model: a host downloads, then unpacks. */
export function voiceInstallPasses(): number {
	return inTauri() ? 2 : 1;
}

export async function preloadVoice(
	tag: string | undefined,
	onProgress?: (progress: DownloadProgress) => void
): Promise<void> {
	const engine = await neuralEngine();
	await engine.install(modelFor(tag), onProgress);
}

export function setTtsEngine(engine: TtsEngine): void {
	if (engine === getTtsEngine()) return;
	writeTtsEngine(engine);
	forgetClips();
}

export function setTtsVoice(voice: TtsVoice): void {
	if (voice === getTtsVoice()) return;
	writeTtsVoice(voice);
	forgetClips();
}

function forgetClips(): void {
	stopSpeaking();
	audioCache.clear();
}

export function stopSpeaking(): void {
	const current = playing;
	playing = null;
	current?.stop();
	cancelWebSpeech();
}

export function ttsAvailable(tag: string | undefined): boolean {
	const engine = getTtsEngine();
	if (engine === 'off') return false;
	return (engine === 'kokoro' && sherpaSupports(tag)) || webSpeechAvailable();
}

const inflight = new Map<string, Promise<Blob>>();

/** The clip from memory, else from disk, else synthesized. */
async function obtainClip(phrase: string, speaker: SherpaVoice): Promise<Blob> {
	const voiceKey = `${speaker.model}:${speaker.name}`;
	const key = audioCacheKey(phrase, voiceKey);
	const cached = audioCache.get(key) ?? inflight.get(key);
	if (cached) return cached;

	const work = (async () => {
		const url = audioCacheUrl(phrase, voiceKey, NEURAL_SPEED);
		// The host synthesizes faster than Cache Storage pays for itself.
		const stored = !inTauri();
		let blob = stored ? await readClip(url) : undefined;
		if (!blob) {
			const engine = await neuralEngine();
			blob = await engine.synthesize(speaker.model, phrase, speaker.id, NEURAL_SPEED);
			if (stored) void writeClip(url, blob);
		}
		audioCache.set(key, blob);
		return blob;
	})();
	inflight.set(key, work);
	try {
		return await work;
	} finally {
		inflight.delete(key);
	}
}

/** Makes a phrase's clip ahead of the tap that will want it. */
export async function warmSpeech(text: string, tag: string | undefined): Promise<void> {
	const phrase = text.trim();
	const speaker = sherpaVoiceFor(tag);
	if (!phrase || !speaker || getTtsEngine() !== 'kokoro') return;
	// `speak` reports a failure when it is one the learner would notice.
	await obtainClip(phrase, speaker).catch(() => {});
}

function playBlob(blob: Blob): Promise<void> {
	const url = URL.createObjectURL(blob);
	const audio = new Audio(url);
	const current = { stop: () => audio.pause() };
	playing = current;
	return new Promise<void>((resolve) => {
		const finish = (): void => {
			if (playing === current) playing = null;
			URL.revokeObjectURL(url);
			resolve();
		};
		audio.onended = finish;
		audio.onerror = () => {
			console.warn('[tts] Could not play the generated audio.');
			finish();
		};
		// A clip cut off by a second tap resolves here.
		audio.onpause = finish;
		audio.play().catch((cause) => {
			console.warn('[tts] Playback was blocked.', cause);
			finish();
		});
	});
}

/**
 * On the host where it can play: WebKitGTK starts an `<audio>` clip about a
 * second late, and its Web Audio output is noise.
 */
async function playClip(blob: Blob): Promise<void> {
	if (hostOutputWorks && inTauri() && (await hostVoice('kokoro'))?.playback) {
		const host = await import('./native');
		const current = { stop: host.stopOnHost };
		try {
			const finished = host.playOnHost(blob);
			playing = current;
			await finished;
			return;
		} catch (cause) {
			if (cause instanceof host.NoAudioOutput) hostOutputWorks = false;
			console.warn('[tts] The host did not play that clip; playing it in the webview.', cause);
		} finally {
			if (playing === current) playing = null;
		}
	}
	return playBlob(blob);
}

/** Says `text`, cutting off whatever is playing; resolves when it has finished. Never throws. */
export async function speak(text: string, tag: string | undefined): Promise<void> {
	const phrase = text.trim();
	const engine = getTtsEngine();
	if (!phrase || engine === 'off') return;

	stopSpeaking();
	const speaker = engine === 'kokoro' ? sherpaVoiceFor(tag) : undefined;
	if (speaker) {
		try {
			await playClip(await obtainClip(phrase, speaker));
			return;
		} catch (cause) {
			console.warn('[tts] Neural voice failed; falling back to the browser voice.', cause);
		}
	}
	await speakWithWebSpeech(phrase, tag);
}
