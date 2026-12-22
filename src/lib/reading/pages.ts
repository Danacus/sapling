/**
 * Cuts a text into pages of whole segments, or sentences of a segment too long for one. Never
 * stored.
 */
import { segmentWords } from '$lib/text';

/** How much text a page may hold, in words: about a paragraph. */
export const PAGE_WORDS = 30;

/** A run of pieces `[start, end)`: a page, or the pieces of one segment. */
interface PageRange {
	start: number;
	end: number;
}

/** Verbatim: the pieces of a segment concatenate back to it. */
interface Piece {
	/** Index of the stored segment this piece is (part of). */
	segment: number;
	text: string;
}

interface Pagination {
	pieces: Piece[];
	pages: PageRange[];
}

/**
 * ICU's count, not the annotated tokens': a page break must not move when the
 * learner adds a word.
 */
export function countWords(text: string): number {
	return segmentWords(text).filter((segment) => segment.isWord).length;
}

let sentenceSegmenter: Intl.Segmenter | null | undefined;

/** `text` cut at ICU's sentence boundaries, verbatim; whole without `Intl.Segmenter`. */
function sentencesOf(text: string): string[] {
	if (sentenceSegmenter === undefined) {
		sentenceSegmenter =
			typeof Intl !== 'undefined' && typeof Intl.Segmenter === 'function'
				? new Intl.Segmenter(undefined, { granularity: 'sentence' })
				: null;
	}
	if (!sentenceSegmenter || !text) return [text];
	return Array.from(sentenceSegmenter.segment(text), (part) => part.segment);
}

/** The sentence of `text` that holds character `offset`, trimmed; clamped at both ends. */
export function sentenceAt(text: string, offset: number): string {
	const sentences = sentencesOf(text);
	let end = 0;
	const holds = sentences.find((sentence) => offset < (end += sentence.length));
	return (holds ?? sentences.at(-1) ?? text).trim() || text.trim();
}

/**
 * Packs `segments` greedily into pages of at most `budget` words. A piece over budget gets a
 * page to itself.
 */
export function paginate(
	segments: readonly { text: string }[],
	budget: number = PAGE_WORDS
): Pagination {
	const pieces: Piece[] = [];
	const lengths: number[] = [];
	segments.forEach((segment, index) => {
		const fits = countWords(segment.text) <= budget;
		for (const text of fits ? [segment.text] : sentencesOf(segment.text)) {
			pieces.push({ segment: index, text });
			lengths.push(countWords(text));
		}
	});

	const pages: PageRange[] = [];
	let start = 0;
	let words = 0;
	for (let i = 0; i < pieces.length; i++) {
		if (i > start && words + lengths[i] > budget) {
			pages.push({ start, end: i });
			start = i;
			words = 0;
		}
		words += lengths[i];
	}
	if (start < pieces.length) pages.push({ start, end: pieces.length });

	return { pieces, pages };
}

export function pieceOffset(pieces: readonly Piece[], index: number): number {
	const piece = pieces[index];
	if (!piece) return 0;
	let offset = 0;
	for (let i = index - 1; i >= 0 && pieces[i].segment === piece.segment; i--) {
		offset += pieces[i].text.length;
	}
	return offset;
}

export function piecesOfSegment(pieces: readonly Piece[], segment: number): PageRange {
	const start = pieces.findIndex((piece) => piece.segment === segment);
	if (start < 0) return { start: 0, end: 0 };
	let end = start + 1;
	while (end < pieces.length && pieces[end].segment === segment) end++;
	return { start, end };
}
