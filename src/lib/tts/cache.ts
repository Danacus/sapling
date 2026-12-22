/**
 * The clip cache's rules, pure: an LRU in memory, and keys and eviction for the one on disk
 * (`audio-store.ts`).
 */

export class LruCache<V> {
	private readonly max: number;
	private readonly entries = new Map<string, V>();

	constructor(max = 50) {
		this.max = Math.max(1, Math.floor(max));
	}

	get(key: string): V | undefined {
		const value = this.entries.get(key);
		if (value === undefined) return undefined;
		this.entries.delete(key);
		this.entries.set(key, value);
		return value;
	}

	set(key: string, value: V): void {
		this.entries.delete(key);
		this.entries.set(key, value);
		while (this.entries.size > this.max) {
			const oldest = this.entries.keys().next().value;
			if (oldest === undefined) break;
			this.entries.delete(oldest);
		}
	}

	clear(): void {
		this.entries.clear();
	}

	get size(): number {
		return this.entries.size;
	}

	keys(): string[] {
		return [...this.entries.keys()];
	}
}

/** Cache key for one clip. The NUL separator cannot occur in either part. */
export function audioCacheKey(text: string, voice: string): string {
	return `${voice}\u0000${text}`;
}

/** Per bucket: about 500 phrases of 24 kHz mono PCM, or several thousand of MP3. */
export const AUDIO_CACHE_MAX_BYTES = 100_000_000;

/** Never fetched; Cache Storage only keys on `https:` URLs. */
const AUDIO_CACHE_ORIGIN = 'https://tts-audio.local';

/**
 * A clip's key: everything that changes the sound is in the path. Bump `v1` to orphan clips
 * when the encoding changes.
 */
export function audioCacheUrl(text: string, voice: string, speed = 1): string {
	// Fixed decimals: 1 and 1.0 must not hash to two different clips.
	const rate = Number.isFinite(speed) ? speed.toFixed(2) : '1.00';
	return `${AUDIO_CACHE_ORIGIN}/v1/${encodeURIComponent(voice)}/${rate}/${encodeURIComponent(text)}`;
}

export interface StoredClip {
	readonly url: string;
	readonly bytes: number;
	readonly usedAt: number;
}

/**
 * The clips to delete to fit `cap`, least recently used first. `keepUrl`, the clip just
 * written, goes last.
 */
export function planEviction(clips: StoredClip[], cap: number, keepUrl?: string): string[] {
	const size = (clip: StoredClip): number => (clip.bytes > 0 ? clip.bytes : 0);

	let total = clips.reduce((sum, clip) => sum + size(clip), 0);
	if (total <= cap) return [];

	const oldestFirst = [...clips].sort(
		(a, b) => a.usedAt - b.usedAt || (a.url < b.url ? -1 : a.url > b.url ? 1 : 0)
	);

	const doomed: string[] = [];
	for (const clip of oldestFirst) {
		if (total <= cap) break;
		if (clip.url === keepUrl) continue;
		doomed.push(clip.url);
		total -= size(clip);
	}

	// Nothing else left to give: the protected clip outweighs the whole budget
	// on its own, so keeping it would break the cap permanently.
	if (total > cap && keepUrl !== undefined && clips.some((clip) => clip.url === keepUrl)) {
		doomed.push(keepUrl);
	}

	return doomed;
}
