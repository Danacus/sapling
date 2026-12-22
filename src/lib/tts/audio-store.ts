/**
 * The clip cache on disk. Every export fails soft: Cache Storage is missing in some private
 * windows and throws when the disk is full.
 */

import { AUDIO_CACHE_MAX_BYTES, planEviction, type StoredClip } from './cache';
import { AUDIO_CACHE_NAME } from './models';

const BYTES_HEADER = 'x-bytes';
const USED_AT_HEADER = 'x-used-at';

const CLIP_TYPE = 'audio/wav';

async function openAudioCache(): Promise<Cache | undefined> {
	try {
		if (typeof caches === 'undefined') return undefined;
		return await caches.open(AUDIO_CACHE_NAME);
	} catch (cause) {
		console.warn('[tts] Audio cache unavailable; clips will not persist.', cause);
		return undefined;
	}
}

function clipResponse(blob: Blob, usedAt: number): Response {
	return new Response(blob, {
		headers: {
			'Content-Type': CLIP_TYPE,
			[BYTES_HEADER]: String(blob.size),
			[USED_AT_HEADER]: String(usedAt)
		}
	});
}

function headerNumber(response: Response, header: string): number {
	const parsed = Number(response.headers.get(header));
	return Number.isFinite(parsed) && parsed > 0 ? parsed : 0;
}

async function listClips(cache: Cache): Promise<StoredClip[]> {
	const requests = await cache.keys();
	const clips: StoredClip[] = [];
	for (const request of requests) {
		const response = await cache.match(request);
		// A key whose response vanished (evicted by the browser mid-walk) has no
		// size to account for; leaving it out means the next write may re-add it.
		if (!response) continue;
		clips.push({
			url: request.url,
			bytes: headerNumber(response, BYTES_HEADER),
			usedAt: headerNumber(response, USED_AT_HEADER)
		});
	}
	return clips;
}

/**
 * Looks up one clip and refreshes its recency, not awaited. Cache Storage cannot edit a header,
 * so that is a full re-`put`.
 */
export async function readClip(url: string): Promise<Blob | undefined> {
	try {
		const cache = await openAudioCache();
		if (!cache) return undefined;

		const hit = await cache.match(url);
		if (!hit) return undefined;

		const blob = await hit.blob();
		void cache.put(url, clipResponse(blob, Date.now())).catch(() => {
			/* recency is a nicety; a failed refresh just ages the clip faster */
		});
		return blob;
	} catch (cause) {
		console.warn('[tts] Could not read the cached clip.', cause);
		return undefined;
	}
}

export async function writeClip(url: string, blob: Blob): Promise<void> {
	try {
		const cache = await openAudioCache();
		if (!cache) return;

		await cache.put(url, clipResponse(blob, Date.now()));

		const doomed = planEviction(await listClips(cache), AUDIO_CACHE_MAX_BYTES, url);
		for (const victim of doomed) await cache.delete(victim);
	} catch (cause) {
		// A quota error is the expected failure here: the clip is already in the
		// memory LRU, so the session is unaffected — only persistence is lost.
		console.warn('[tts] Could not cache the clip.', cause);
	}
}

export async function audioCacheBytes(): Promise<number> {
	try {
		const cache = await openAudioCache();
		if (!cache) return 0;
		return (await listClips(cache)).reduce((total, clip) => total + clip.bytes, 0);
	} catch (cause) {
		console.warn('[tts] Could not measure the audio cache.', cause);
		return 0;
	}
}

/**
 * Drops every stored clip. The model files live in a different bucket and are
 * untouched — clearing clips must never cost a 439 MB re-download.
 */
export async function clearAudioCache(): Promise<void> {
	try {
		if (typeof caches === 'undefined') return;
		await caches.delete(AUDIO_CACHE_NAME);
	} catch (cause) {
		console.warn('[tts] Could not clear the audio cache.', cause);
	}
}
