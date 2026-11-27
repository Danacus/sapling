/**
 * What a writing prompt shows: the word with the character blanked, and that
 * character's reading inside the word — the local romanizer's, over the whole
 * word so context settles a polyphone (行 in 银行), never a model's.
 */
import type { Romanizer } from '$lib/romanize';

export interface PromptPart {
	text: string;
	blank: boolean;
}

/** `word` cut around every occurrence of `character`, which is blanked. */
export function blankedWord(word: string, character: string): PromptPart[] {
	const parts: PromptPart[] = [];
	for (const c of Array.from(word)) {
		const blank = c === character;
		const last = parts.at(-1);
		if (last && !last.blank && !blank) last.text += c;
		else parts.push({ text: c, blank });
	}
	return parts;
}

/** The reading of `character`'s first occurrence in `word`, or `null` when there is none. */
export function readingInWord(
	romanizer: Romanizer | null,
	word: string,
	character: string
): string | null {
	if (!romanizer) return null;
	for (const token of romanizer.tokenize(word)) {
		const chars = Array.from(token.text);
		const at = chars.indexOf(character);
		if (at < 0) continue;
		if (!token.reading) return null;
		const syllables = token.reading.split(' ');
		return syllables.length === chars.length ? syllables[at] : null;
	}
	return null;
}
