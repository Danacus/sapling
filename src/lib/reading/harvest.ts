import type { ReadingWord } from './annotate';
import { sentenceAt } from './pages';

export interface WordCandidate {
	/** Spelling and reading: what makes it one entry. */
	id: string;
	term: string;
	reading: string | null;
	count: number;
	sentence: string;
	/** A legacy "known" mark. */
	known: boolean;
	/** Where it is first used: the segment's index, and the character offset into it. */
	segment: number;
	offset: number;
}

/**
 * Every word with a letter in it that is not `tracked`, once per spelling and
 * reading (长 `cháng` and 长 `zhǎng` are two cards), in order of first use.
 */
export function harvestWords(
	segments: readonly { text: string; words: readonly ReadingWord[] }[]
): WordCandidate[] {
	const found = new Map<string, WordCandidate>();
	for (const [index, segment] of segments.entries()) {
		let offset = 0;
		for (const word of segment.words) {
			const at = offset;
			offset += word.text.length;
			if (!word.key || word.status === 'tracked' || !/\p{L}/u.test(word.text)) continue;
			const id = `${word.key}|${word.reading ?? ''}`;
			const seen = found.get(id);
			if (seen) {
				seen.count += 1;
				continue;
			}
			found.set(id, {
				id,
				term: word.text,
				reading: word.reading,
				count: 1,
				sentence: sentenceAt(segment.text, at),
				known: word.status === 'known',
				segment: index,
				offset: at
			});
		}
	}
	return [...found.values()];
}
