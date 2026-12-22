/**
 * The clip caches on disk, one bucket per source of speech (`models.ts`). Every export fails soft: Cache Storage is missing in some private
 * windows and throws when the disk is full.
 */

import { AUDIO_CACHE_MAX_BYTES, planEviction, type StoredClip } from './cache';
import { AUDIO_CACHE_NAME, onlineCacheModel } from './models';

const BYTES_HEADER = 'x-bytes';
const USED_AT_HEADER = 'x-used-at';

async function openAudioCache(bucket: string): Promise<Cache | undefined> {
	try {
		if (typeof caches === 'undefined') return undefined;
		return await caches.open(bucket);
	} catch (cause) {
		console.warn('[tts] Audio cache unavailable; clips will not persist.', cause);
		return undefined;
	}
}

function clipResponse(blob: Blob, usedAt: number): Response {
	return new Response(blob, {
		headers: {
			'Content-Type': blob.type,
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
export async function readClip(bucket: string, url: string): Promise<Blob | undefined> {
	try {
		const cache = await openAudioCache(bucket);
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

export async function writeClip(bucket: string, url: string, blob: Blob): Promise<void> {
	try {
		const cache = await openAudioCache(bucket);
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

export interface AudioCacheInfo {
	readonly bucket: string;
	/** The hosted model whose clips these are; absent for the downloaded voices. */
	readonly model?: string;
	readonly bytes: number;
}

/** Every bucket of clips, those of a hosted model no longer in use included. */
export async function audioCaches(): Promise<AudioCacheInfo[]> {
	try {
		if (typeof caches === 'undefined') return [];
		const found: AudioCacheInfo[] = [];
		for (const bucket of await caches.keys()) {
			const model = onlineCacheModel(bucket);
			if (!model && bucket !== AUDIO_CACHE_NAME) continue;
			const clips = await listClips(await caches.open(bucket));
			found.push({ bucket, model, bytes: clips.reduce((total, clip) => total + clip.bytes, 0) });
		}
		return found;
	} catch (cause) {
		console.warn('[tts] Could not measure the audio caches.', cause);
		return [];
	}
}

/**
 * Drops one bucket of clips. The model files live in a different bucket and are
 * untouched — clearing clips must never cost a 439 MB re-download.
 */
export async function clearAudioCache(bucket: string): Promise<void> {
	try {
		if (typeof caches === 'undefined') return;
		await caches.delete(bucket);
	} catch (cause) {
		console.warn('[tts] Could not clear the audio cache.', cause);
	}
}
