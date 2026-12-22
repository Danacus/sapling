import { reviewsOf } from '$lib/srs';
import { inTargetScript } from '$lib/text';
import type { KnowledgeItem, ReadingText, Segment } from '$lib/types';

import { createTermTokenizer, wordKey } from './tokenize';

type ComprehensionBand = 'mastered' | 'ready' | 'stretch' | 'hard';

export const MASTERED_FLOOR = 0.96;
export const READY_FLOOR = 0.75;
const STRETCH_FLOOR = 0.45;
/** Easy enough to follow without constant lookups, with enough left to learn. */
export const SWEET_SPOT = 0.85;

/**
 * How much of a text the learner knows. A word is known once it was reviewed or
 * marked known; one added and never reviewed is only queued.
 */
export interface TextProgress {
	/** Shares of the running words, in `[0, 1]`. */
	knownRatio: number;
	queuedRatio: number;
	percent: number;
	unknownUnique: number;
	queuedUnique: number;
	band: ComprehensionBand;
}

export function bandOf(
	knownRatio: number,
	unknownUnique: number,
	queuedUnique: number
): ComprehensionBand {
	if (knownRatio >= MASTERED_FLOOR || unknownUnique + queuedUnique === 0) return 'mastered';
	if (knownRatio >= READY_FLOOR) return 'ready';
	return knownRatio >= STRETCH_FLOOR ? 'stretch' : 'hard';
}

/** Prepares the learner's words once, for measuring many texts; `undefined` for a text with no words. */
export function progressMeter(
	items: readonly KnowledgeItem[],
	knownTerms: readonly string[],
	targetTag?: string
): (segments: readonly Segment[]) => TextProgress | undefined {
	const tokenize = createTermTokenizer([...knownTerms, ...items.map((item) => item.term)]);
	const known = new Set([
		...knownTerms.map(wordKey),
		...items.filter((item) => reviewsOf(item) > 0).map((item) => wordKey(item.term))
	]);
	const held = new Set(items.map((item) => wordKey(item.term)));

	return (segments) => {
		const words = segments
			.flatMap((segment) => tokenize(segment.text))
			.filter(({ text }) => /\p{L}/u.test(text) && (!targetTag || inTargetScript(text, targetTag)))
			.map(({ text }) => wordKey(text));
		if (words.length === 0) return undefined;

		const learning = words.filter((key) => !known.has(key));
		const queued = learning.filter((key) => held.has(key));
		const knownRatio = (words.length - learning.length) / words.length;
		const queuedUnique = new Set(queued).size;
		const unknownUnique = new Set(learning).size - queuedUnique;
		return {
			knownRatio,
			queuedRatio: queued.length / words.length,
			percent: Math.round(knownRatio * 100),
			unknownUnique,
			queuedUnique,
			band: bandOf(knownRatio, unknownUnique, queuedUnique)
		};
	};
}

export function measureLibraryProgress(
	texts: readonly Pick<ReadingText, 'id' | 'segments'>[],
	items: readonly KnowledgeItem[],
	knownTerms: readonly string[],
	targetTag?: string
): Map<string, TextProgress> {
	const measure = progressMeter(items, knownTerms, targetTag);
	const out = new Map<string, TextProgress>();
	for (const { id, segments } of texts) {
		const progress = measure(segments);
		if (progress) out.set(id, progress);
	}
	return out;
}

/** Higher is a better read right now: nearest the sweet spot, mastered texts behind all others. */
export function recommendationScore({ band, knownRatio }: TextProgress): number {
	return band === 'mastered' ? -knownRatio : 1 - Math.abs(knownRatio - SWEET_SPOT);
}

/** The best text to read right now; `undefined` when none has anything left to learn. */
export function recommendText<T extends Pick<ReadingText, 'id'>>(
	texts: readonly T[],
	progress: ReadonlyMap<string, TextProgress>
): { text: T; progress: TextProgress } | undefined {
	return texts
		.flatMap((text) => {
			const found = progress.get(text.id);
			return found && found.band !== 'mastered' ? [{ text, progress: found }] : [];
		})
		.sort((a, b) => recommendationScore(b.progress) - recommendationScore(a.progress))[0];
}
