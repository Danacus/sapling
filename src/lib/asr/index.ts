import type { DownloadProgress } from '$lib/host-progress';
import { inTauri } from '$lib/platform';
import { primarySubtag } from '$lib/text';

import type { NativeAsrStatus } from './native';
import {
	dictateWithWebSpeech,
	webSpeechRecognitionAvailable,
	type DictationHandlers,
	type DictationSession
} from './webspeech';

export { appendDictation } from './compose';
export type { DictationSession } from './webspeech';

interface HostDictation {
	status: NativeAsrStatus;
	module: typeof import('./native');
}

let host: HostDictation | undefined;
let probe: Promise<HostDictation | undefined> | undefined;

/** The Tauri host's recognizer, asked for once; `undefined` in a browser or a host built without one. */
function hostDictation(): Promise<HostDictation | undefined> {
	probe ??= (async () => {
		if (!inTauri()) return undefined;
		try {
			const module = await import('./native');
			host = { status: await module.nativeAsrStatus(), module };
			return host;
		} catch (cause) {
			console.warn('[asr] This host has no recognizer of its own.', cause);
			return undefined;
		}
	})();
	return probe;
}

function covers(dictation: HostDictation | undefined, tag: string | undefined): boolean {
	const primary = primarySubtag(tag);
	return primary !== undefined && (dictation?.status.languages.includes(primary) ?? false);
}

function ready(dictation: HostDictation | undefined, tag: string): boolean {
	return covers(dictation, tag) && dictation?.status.installed === true;
}

/** Whether to draw the microphone button. Ask it before `listen`, which reads what it found. */
export async function dictationAvailable(tag?: string): Promise<boolean> {
	if (!tag) return false;
	if (inTauri()) return ready(await hostDictation(), tag);
	return webSpeechRecognitionAvailable();
}

export async function dictationCoversLanguage(tag?: string): Promise<boolean> {
	return covers(await hostDictation(), tag);
}

/** Hears one utterance. `undefined` means nothing started and no handler will fire. */
export function listen(
	tag: string | undefined,
	handlers: DictationHandlers
): DictationSession | undefined {
	if (!tag) return undefined;
	if (ready(host, tag)) return host?.module.dictateNatively(handlers);
	// Android's WebView advertises Web Speech with no service behind it.
	if (inTauri()) return undefined;
	return dictateWithWebSpeech(tag, handlers);
}

export async function dictationDownloadBytes(): Promise<number> {
	return (await hostDictation())?.status.downloadBytes ?? 0;
}

export async function dictationModelInstalled(): Promise<boolean> {
	return (await hostDictation())?.status.installed ?? false;
}

export async function preloadDictationModel(
	onProgress?: (progress: DownloadProgress) => void
): Promise<void> {
	const dictation = await hostDictation();
	if (!dictation) throw new Error('this host has no recognizer of its own');
	await dictation.module.installAsrModel(onProgress);
	dictation.status.installed = true;
}
