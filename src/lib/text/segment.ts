/**
 * Word boundaries from ICU. It prefers 自行 + 车 to 自行车, so callers lay the learner's own terms on
 * top.
 */

import { usesInterWordSpaces } from './script';

interface WordSegment {
	text: string;
	/**
	 * True for word-like segments; false for whitespace, punctuation and symbols
	 * — `Intl.Segmenter`'s own `isWordLike`, which the fallback reproduces.
	 */
	isWord: boolean;
}

/** Expensive to construct. Keyed by locale, `''` for the host's default. */
const segmenters = new Map<string, Intl.Segmenter>();

function segmenterFor(locale: string | undefined): Intl.Segmenter | undefined {
	if (typeof Intl === 'undefined' || typeof Intl.Segmenter !== 'function') return undefined;
	const key = locale ?? '';
	const cached = segmenters.get(key);
	if (cached) return cached;
	const made = new Intl.Segmenter(locale, { granularity: 'word' });
	segmenters.set(key, made);
	return made;
}

const WORD_CHAR = /[\p{L}\p{M}\p{N}]/u;

/**
 * For hosts without `Intl.Segmenter`: a worse cut, but the pieces still concatenate to the
 * input.
 */
function fallbackSegments(text: string): WordSegment[] {
	const chars = [...text];
	const out: WordSegment[] = [];
	let i = 0;

	while (i < chars.length) {
		if (!WORD_CHAR.test(chars[i])) {
			let end = i + 1;
			while (end < chars.length && !WORD_CHAR.test(chars[end])) end++;
			out.push({ text: chars.slice(i, end).join(''), isWord: false });
			i = end;
			continue;
		}
		if (!usesInterWordSpaces(chars[i])) {
			out.push({ text: chars[i], isWord: true });
			i++;
			continue;
		}
		let end = i + 1;
		while (end < chars.length && WORD_CHAR.test(chars[end]) && usesInterWordSpaces(chars[end])) {
			end++;
		}
		out.push({ text: chars.slice(i, end).join(''), isWord: true });
		i = end;
	}

	return out;
}

/** `text` as word and non-word pieces that concatenate to the input. */
export function segmentWords(text: string, locale?: string): WordSegment[] {
	if (!text) return [];

	const segmenter = segmenterFor(locale);
	if (!segmenter) return fallbackSegments(text);

	const out: WordSegment[] = [];
	for (const segment of segmenter.segment(text)) {
		out.push({ text: segment.segment, isWord: segment.isWordLike === true });
	}
	return out;
}
