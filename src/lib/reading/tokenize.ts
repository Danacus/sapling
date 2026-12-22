/**
 * The tokenizer for languages with no romanizer. The learner's own terms win by longest match,
 * and the tokens reproduce the input exactly.
 */
import type { RomanizedToken } from '$lib/romanize';
import { segmentWords, termKey, usesInterWordSpaces } from '$lib/text';

/**
 * The one spelling normalization. A spelling is not a card: two cards may share
 * a term and differ in reading (`cardKey`).
 */
export const wordKey = termKey;

/** Letters, marks and digits: what a word is made of. */
const WORD_CHAR = /[\p{L}\p{M}\p{N}]/u;

/** Joins a word only between two word characters: `l'école`, `no-one`. */
const INNER_CHAR = /['’ʼ-]/;

function isWordChar(ch: string): boolean {
	return WORD_CHAR.test(ch);
}

interface PreparedTerm {
	key: string;
	/** Length in code points, which is the span it claims in the text. */
	length: number;
}

function prepareTerms(terms: readonly string[]): Map<string, PreparedTerm[]> {
	const seen = new Set<string>();
	const buckets = new Map<string, PreparedTerm[]>();

	for (const raw of terms) {
		const trimmed = raw.trim();
		if (!trimmed) continue;
		const key = wordKey(trimmed);
		if (!key || seen.has(key)) continue;
		seen.add(key);

		const chars = [...trimmed];
		const first = wordKey(chars[0]);
		const bucket = buckets.get(first);
		const prepared: PreparedTerm = { key, length: chars.length };
		if (bucket) bucket.push(prepared);
		else buckets.set(first, [prepared]);
	}

	for (const bucket of buckets.values()) bucket.sort((a, b) => b.length - a.length);
	return buckets;
}

/** How many code points a term claims starting at `start`, or `0`. */
function termSpanAt(
	chars: readonly string[],
	start: number,
	buckets: Map<string, PreparedTerm[]>
): number {
	const bucket = buckets.get(wordKey(chars[start]));
	if (!bucket) return 0;

	for (const term of bucket) {
		const end = start + term.length;
		if (end > chars.length) continue;
		if (!isWordChar(chars[end - 1])) continue;
		if (wordKey(chars.slice(start, end).join('')) !== term.key) continue;
		// In a spaced script `por` may not eat into `portal`; 中国 may end inside 中国人.
		const next = chars[end];
		if (
			next !== undefined &&
			isWordChar(next) &&
			usesInterWordSpaces(next) &&
			usesInterWordSpaces(chars[end - 1])
		) {
			continue;
		}
		return term.length;
	}
	return 0;
}

function wordRunEnd(chars: readonly string[], start: number): number {
	let i = start + 1;
	while (i < chars.length) {
		if (isWordChar(chars[i])) {
			i++;
			continue;
		}
		if (INNER_CHAR.test(chars[i]) && i + 1 < chars.length && isWordChar(chars[i + 1])) {
			i += 2;
			continue;
		}
		break;
	}
	return i;
}

/**
 * A spaced script: word runs, with terms claiming spans across them. Not ICU,
 * which cuts `no-one` into three.
 */
function tokenizeSpaced(chars: readonly string[], buckets: Map<string, PreparedTerm[]>) {
	const tokens: RomanizedToken[] = [];
	let i = 0;
	while (i < chars.length) {
		if (!isWordChar(chars[i])) {
			let end = i + 1;
			while (end < chars.length && !isWordChar(chars[end])) end++;
			tokens.push({ text: chars.slice(i, end).join(''), reading: null });
			i = end;
			continue;
		}
		const span = termSpanAt(chars, i, buckets);
		const end = span > 0 ? i + span : wordRunEnd(chars, i);
		tokens.push({ text: chars.slice(i, end).join(''), reading: null });
		i = end;
	}
	return tokens;
}

/** Where each segment ends, indexed by the code points it covers. */
function segmentEnds(text: string, chars: readonly string[]): { end: number; isWord: boolean }[] {
	const out: { end: number; isWord: boolean }[] = new Array(chars.length);
	let pos = 0;
	for (const segment of segmentWords(text)) {
		const length = [...segment.text].length;
		pos += length;
		for (let k = 0; k < length; k++) out[pos - length + k] = { end: pos, isWord: segment.isWord };
	}
	return out;
}

/** An unspaced script: ICU's boundaries, with the learner's terms on top. */
function tokenizeSegmented(
	text: string,
	chars: readonly string[],
	buckets: Map<string, PreparedTerm[]>
) {
	const bounds = segmentEnds(text, chars);
	const tokens: RomanizedToken[] = [];

	let i = 0;
	while (i < chars.length) {
		const here = bounds[i];
		if (!here?.isWord) {
			// Consecutive non-word segments read as one run of punctuation.
			let end = here?.end ?? i + 1;
			while (end < chars.length && !bounds[end]?.isWord) end = bounds[end]?.end ?? end + 1;
			tokens.push({ text: chars.slice(i, end).join(''), reading: null });
			i = end;
			continue;
		}
		const span = termSpanAt(chars, i, buckets);
		const end = span > 0 ? i + span : here.end;
		tokens.push({ text: chars.slice(i, end).join(''), reading: null });
		i = end;
	}

	return tokens;
}

/** Prepares `terms` once, for tokenizing many lines against one vocabulary. */
export function createTermTokenizer(
	terms: readonly string[] = []
): (text: string) => RomanizedToken[] {
	const buckets = prepareTerms(terms);
	return (text: string): RomanizedToken[] => {
		if (!text) return [];
		const chars = [...text];
		return usesInterWordSpaces(text)
			? tokenizeSpaced(chars, buckets)
			: tokenizeSegmented(text, chars, buckets);
	};
}

export function tokenizeByTerms(text: string, terms: readonly string[] = []): RomanizedToken[] {
	return createTermTokenizer(terms)(text);
}
