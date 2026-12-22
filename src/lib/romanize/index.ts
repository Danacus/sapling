import { primarySubtag } from '$lib/text';

import type { Romanizer } from './types';

export type { RomanizedToken, Romanizer } from './types';
export { itemReadingTokens } from './item';

/**
 * By primary subtag, each a lazy chunk. Cantonese has its own subtag, `yue`, and
 * is absent: pinyin would be wrong for it.
 */
const LOADERS: Readonly<Record<string, () => Promise<Romanizer>>> = {
	zh: async () => (await import('./zh')).zhRomanizer
};

const pending = new Map<string, Promise<Romanizer>>();

function keyFor(tag: string | undefined): string | undefined {
	const primary = primarySubtag(tag);
	return primary && primary in LOADERS ? primary : undefined;
}

export function hasLocalRomanizer(tag: string | undefined): boolean {
	return keyFor(tag) !== undefined;
}

/** Languages in a script other than Latin, for which the lesson prompt asks for readings. */
const WRITTEN_WITH_READINGS: ReadonlySet<string> = new Set([
	'am',
	'ar',
	'be',
	'bg',
	'bn',
	'el',
	'fa',
	'gu',
	'he',
	'hi',
	'hy',
	'ja',
	'ka',
	'kk',
	'km',
	'kn',
	'ko',
	'lo',
	'mk',
	'ml',
	'mn',
	'mr',
	'my',
	'ne',
	'pa',
	'ru',
	'si',
	'sr',
	'ta',
	'te',
	'th',
	'uk',
	'ur',
	'yue',
	'zh'
]);

/** Whether a challenge in this language carries readings. */
export function writtenWithReadings(tag: string | undefined): boolean {
	const primary = primarySubtag(tag);
	return primary !== undefined && WRITTEN_WITH_READINGS.has(primary);
}

/** The language's romanizer, or `null` when it has none. A failed fetch may be retried. */
export async function loadRomanizer(tag: string | undefined): Promise<Romanizer | null> {
	const key = keyFor(tag);
	if (!key) return null;

	let load = pending.get(key);
	if (!load) {
		load = LOADERS[key]();
		load.catch(() => pending.delete(key));
		pending.set(key, load);
	}
	return load;
}
