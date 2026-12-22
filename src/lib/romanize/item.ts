/**
 * The reading of one word. The stored one is authoritative, since only it tells 长 cháng from 长
 * zhǎng; the local romanizer may split it per character but never contradict it.
 */

import { foldDiacritics, readingKey } from '$lib/text';
import type { RomanizedToken, Romanizer } from './types';

export interface ReadableItem {
	term: string;
	romanization?: string | null;
}

/** Folds tones, case and separators away: `Nǐ hǎo` and `ni'hao` key the same. */
export function readingFold(reading: string): string {
	return readingKey(foldDiacritics(reading)).replace(/['’\-·.]/g, '');
}

const HAN = /^\p{Script=Han}+$/u;

/** One token per character when the reading has one syllable per character, else unchanged. */
function perCharacter(token: RomanizedToken): RomanizedToken[] {
	if (!token.reading || !HAN.test(token.text)) return [token];
	const chars = [...token.text];
	const syllables = token.reading.split(' ');
	if (chars.length !== syllables.length || chars.length < 2) return [token];
	return chars.map((text, i) => ({ text, reading: syllables[i] }));
}

/** Ruby tokens for `item`'s term, or `null` when there is no reading to show. */
export function itemReadingTokens(
	item: ReadableItem,
	romanizer: Romanizer | null | undefined
): RomanizedToken[] | null {
	const term = item.term.trim();
	if (!term) return null;
	const stored = item.romanization?.trim() || null;

	const local = romanizer ? romanizer.tokenize(term, [term]).flatMap(perCharacter) : [];
	const localReading = local
		.map((token) => token.reading)
		.filter((reading): reading is string => !!reading)
		.join(' ');

	if (stored) {
		const agree = localReading !== '' && readingFold(localReading) === readingFold(stored);
		return agree ? local : [{ text: term, reading: stored }];
	}
	return localReading === '' ? null : local;
}
