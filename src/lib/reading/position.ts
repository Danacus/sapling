import type { ReadingWord } from './annotate';

/**
 * An open word: its line, and the character offset it starts at. An offset and
 * not a word index, because adding a word can re-cut the line around it.
 */
export interface WordPosition {
	line: number;
	offset: number;
}

export function wordAt(
	words: readonly ReadingWord[],
	offset: number
): { index: number; word: ReadingWord } | undefined {
	let at = 0;
	for (const [index, word] of words.entries()) {
		const end = at + word.text.length;
		if (offset >= at && offset < end) return { index, word };
		at = end;
	}
	return undefined;
}

export function offsetOf(words: readonly ReadingWord[], index: number): number {
	let at = 0;
	for (let i = 0; i < index && i < words.length; i++) at += words[i].text.length;
	return at;
}

/** Whether a word can be filed with a reading: it has letters, and none are Latin. */
export function offersReading(text: string): boolean {
	return /\p{L}/u.test(text) && !/\p{Script=Latin}/u.test(text);
}
