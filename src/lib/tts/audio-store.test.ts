import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { audioCaches, clearAudioCache, readClip, writeClip } from './audio-store';
import { AUDIO_CACHE_NAME, MODEL_CACHE_NAME, onlineCacheName } from './models';

/** As much of Cache Storage as the store uses. */
function fakeCaches() {
	const buckets = new Map<string, Map<string, Response>>();
	return {
		keys: async () => [...buckets.keys()],
		delete: async (name: string) => buckets.delete(name),
		open: async (name: string) => {
			const entries = buckets.get(name) ?? new Map<string, Response>();
			buckets.set(name, entries);
			const urlOf = (request: string | Request) =>
				typeof request === 'string' ? request : request.url;
			return {
				keys: async () => [...entries.keys()].map((url) => new Request(url)),
				match: async (request: string | Request) => entries.get(urlOf(request))?.clone(),
				put: async (request: string, response: Response) => void entries.set(request, response),
				delete: async (request: string) => entries.delete(request)
			};
		}
	};
}

const URL_ = 'https://tts-audio.local/v1/voice/1.00/hola';
const A = onlineCacheName('lab/model-a');
const B = onlineCacheName('lab/model-b');

beforeEach(() => {
	vi.stubGlobal('caches', fakeCaches());
});

afterEach(() => {
	vi.unstubAllGlobals();
});

describe('one clip cache per model', () => {
	it('never answers one model with another’s clip', async () => {
		await writeClip(A, URL_, new Blob(['aaa'], { type: 'audio/mpeg' }));

		expect(await readClip(B, URL_)).toBeUndefined();
		expect(await readClip(AUDIO_CACHE_NAME, URL_)).toBeUndefined();
		const clip = await readClip(A, URL_);
		expect(await clip?.text()).toBe('aaa');
		expect(clip?.type).toBe('audio/mpeg');
	});

	it('measures and clears each on its own, and leaves the voice models alone', async () => {
		await caches.open(MODEL_CACHE_NAME);
		await writeClip(AUDIO_CACHE_NAME, URL_, new Blob(['wav']));
		await writeClip(A, URL_, new Blob(['aaaa']));
		await writeClip(B, URL_, new Blob(['bb']));

		await clearAudioCache(A);

		expect(await audioCaches()).toEqual([
			{ bucket: AUDIO_CACHE_NAME, model: undefined, bytes: 3 },
			{ bucket: B, model: 'lab/model-b', bytes: 2 }
		]);
		expect(await caches.keys()).toContain(MODEL_CACHE_NAME);
	});
});
