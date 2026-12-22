/** Speech on a Tauri host: the same models, run by the host. Imported dynamically, only there. */
import { invoke } from '@tauri-apps/api/core';

import { withHostProgress, type DownloadProgress } from '$lib/host-progress';

import type { TtsModelId } from './models';

export interface NativeVoiceStatus {
	model: string;
	installed: boolean;
	bytes: number;
	downloadBytes: number;
	loaded: boolean;
	/** Whether the host plays clips too: the desktop does, the Android build has no `tts_play`. */
	playback: boolean;
}

/** The host has no audio output at all, as opposed to refusing one clip. */
export class NoAudioOutput extends Error {}

/** How `tts_play` words that; named in `crates/sapling-speech/src/tts/play.rs` too. */
const NO_OUTPUT_DEVICE = 'no audio output device';

export function nativeVoiceStatus(model: TtsModelId): Promise<NativeVoiceStatus> {
	return invoke('tts_status', { model });
}

/** Downloads and unpacks the model if it is missing. The first phrase loads it. */
export function installNative(
	model: TtsModelId,
	onProgress?: (progress: DownloadProgress) => void
): Promise<void> {
	return withHostProgress('tts://model-progress', onProgress, () =>
		invoke('tts_download', { model })
	);
}

export async function synthesizeNatively(
	model: TtsModelId,
	text: string,
	speakerId: number,
	speed: number
): Promise<Blob> {
	const wav = await invoke<ArrayBuffer>('tts_synthesize', { model, text, sid: speakerId, speed });
	return new Blob([wav], { type: 'audio/wav' });
}

/** Plays a clip, cutting off the one before; resolves when it finishes or is stopped. */
export async function playOnHost(clip: Blob): Promise<void> {
	// A raw IPC body: as JSON a clip is megabytes of digits.
	const bytes = new Uint8Array(await clip.arrayBuffer());
	try {
		await invoke('tts_play', bytes);
	} catch (cause) {
		const message = String(cause);
		if (message.startsWith(NO_OUTPUT_DEVICE)) throw new NoAudioOutput(message);
		throw cause instanceof Error ? cause : new Error(message);
	}
}

/** Sent without awaiting anything first: a stop that overtakes the next `tts_play` silences the new word. */
export function stopOnHost(): void {
	invoke('tts_stop').catch((cause: unknown) => {
		console.warn('[tts] Could not stop the clip playing on the host.', cause);
	});
}
