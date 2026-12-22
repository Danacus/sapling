/**
 * The word with its character blanked, and the reading taken from the whole word so context
 * settles a polyphone.
 */
import type { Romanizer } from '$lib/romanize';

interface PromptPart {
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
