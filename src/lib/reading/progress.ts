/**
 * Comprehension progress for a stored text: how much of it the learner already
 * knows, derived honestly from their `read` cards and legacy known marks.
 *
 * Pure and stateless in the `$lib/reading` style: never touches the database
 * or the clock. The library page computes it on load across all stored texts so
 * each card can show where the learner stands and the shelf can sort or
 * recommend what is worth watching or reading right now.
 *
 * **Known** means a word has actually been learnt in Review (`reviewsOf > 0`)
 * or carries a legacy known mark (`wordMarked`). A word added to the garden
 * that has never been reviewed yet counts as **queued** (in your deck, not yet
 * learnt) — never inflated into known coverage before FSRS has seen it.
 */

import { reviewsOf } from '$lib/srs';
import { inTargetScript } from '$lib/text';
import type { KnowledgeItem, ReadingText, Segment } from '$lib/types';

import { createTermTokenizer, wordKey } from './tokenize';

/** Coarse comprehension band for a text, derived from running-word coverage. */
export type ComprehensionBand = 'mastered' | 'ready' | 'stretch' | 'hard';

/**
 * Thresholds for {@link bandOf} and {@link recommendationScore}.
 *
 * Around 85% running-word coverage is the comprehensible-input sweet spot:
 * comfortable enough to follow without constant lookups, with enough fresh
 * words to stay engaging. Past 96% a text is effectively mastered and tends to
 * feel repetitive unless watched for pure listening fluency.
 */
export const READY_FLOOR = 0.75;
export const MASTERED_FLOOR = 0.96;
export const STRETCH_FLOOR = 0.45;
export const SWEET_SPOT = 0.85;

/** Running-word and unique-word comprehension metrics for one text. */
export interface TextProgress {
	/** Running target-script word occurrences in the text. */
	totalTokens: number;
	/** Running occurrences of words learnt in Review (`reviews > 0`) or marked known. */
	knownTokens: number;
	/** Running occurrences of words in the garden awaiting their first Review (`reviews === 0`). */
	queuedTokens: number;
	/** `knownTokens / totalTokens`, in `[0, 1]`; `0` when `totalTokens === 0`. */
	knownRatio: number;
	/** `(knownTokens + queuedTokens) / totalTokens`, in `[0, 1]`. */
	trackedRatio: number;
	/** Rounded whole-percent comprehension (`0..100`). */
	percent: number;
	/** Distinct target-script words in the text not yet in the garden or marked known. */
	unknownUnique: number;
	/** Distinct target-script words in the text waiting for their first review. */
	queuedUnique: number;
	/** Distinct target-script words in the text across all statuses. */
	totalUnique: number;
	band: ComprehensionBand;
}

/** Letters in it: punctuation, whitespace and bare numbers are not words. */
function isWordLike(text: string): boolean {
	return /\p{L}/u.test(text);
}

/** Classifies running-word comprehension into four actionable bands. */
export function bandOf(
	knownRatio: number,
	unknownUnique: number,
	queuedUnique: number
): ComprehensionBand {
	if (knownRatio >= MASTERED_FLOOR || (unknownUnique === 0 && queuedUnique === 0)) {
		return 'mastered';
	}
	if (knownRatio >= READY_FLOOR) return 'ready';
	if (knownRatio >= STRETCH_FLOOR) return 'stretch';
	return 'hard';
}

/**
 * Reusable vocabulary index built once per library render, so measuring many
 * texts only prepares the lookup sets and term buckets a single time.
 */
export interface ProgressIndex {
	readonly targetTag?: string;
	readonly knownKeys: ReadonlySet<string>;
	readonly queuedKeys: ReadonlySet<string>;
	readonly tokenize: (text: string) => { text: string }[];
}

/** Builds a {@link ProgressIndex} from the learner's garden and legacy known marks. */
export function buildProgressIndex(
	items: readonly KnowledgeItem[],
	knownTerms: readonly string[],
	targetTag?: string
): ProgressIndex {
	const knownKeys = new Set<string>();
	const queuedKeys = new Set<string>();
	const terms: string[] = [];
	const seenTerms = new Set<string>();

	const recordTerm = (raw: string): string => {
		const trimmed = raw.trim();
		if (!trimmed) return '';
		const key = wordKey(trimmed);
		if (!key) return '';
		if (!seenTerms.has(key)) {
			seenTerms.add(key);
			terms.push(trimmed);
		}
		return key;
	};

	for (const term of knownTerms) {
		const key = recordTerm(term);
		if (key) knownKeys.add(key);
	}

	for (const item of items) {
		const key = recordTerm(item.term);
		if (!key) continue;
		if (reviewsOf(item) > 0) {
			knownKeys.add(key);
			queuedKeys.delete(key);
		} else if (!knownKeys.has(key)) {
			queuedKeys.add(key);
		}
	}

	return {
		targetTag,
		knownKeys,
		queuedKeys,
		tokenize: createTermTokenizer(terms)
	};
}

/** Measures comprehension progress for one text's segments against a {@link ProgressIndex}. */
export function measureSegments(segments: readonly Segment[], index: ProgressIndex): TextProgress {
	let totalTokens = 0;
	let knownTokens = 0;
	let queuedTokens = 0;
	const seenAll = new Set<string>();
	const seenUnknown = new Set<string>();
	const seenQueued = new Set<string>();

	for (const segment of segments) {
		if (!segment.text) continue;
		for (const token of index.tokenize(segment.text)) {
			if (!isWordLike(token.text)) continue;
			if (index.targetTag && !inTargetScript(token.text, index.targetTag)) continue;
			const key = wordKey(token.text);
			if (!key) continue;

			totalTokens += 1;
			seenAll.add(key);
			if (index.knownKeys.has(key)) {
				knownTokens += 1;
			} else if (index.queuedKeys.has(key)) {
				queuedTokens += 1;
				seenQueued.add(key);
			} else {
				seenUnknown.add(key);
			}
		}
	}

	if (totalTokens === 0) {
		return {
			totalTokens: 0,
			knownTokens: 0,
			queuedTokens: 0,
			knownRatio: 0,
			trackedRatio: 0,
			percent: 0,
			unknownUnique: 0,
			queuedUnique: 0,
			totalUnique: 0,
			band: 'hard'
		};
	}

	const knownRatio = knownTokens / totalTokens;
	const trackedRatio = (knownTokens + queuedTokens) / totalTokens;
	const unknownUnique = seenUnknown.size;
	const queuedUnique = seenQueued.size;

	return {
		totalTokens,
		knownTokens,
		queuedTokens,
		knownRatio,
		trackedRatio,
		percent: Math.round(knownRatio * 100),
		unknownUnique,
		queuedUnique,
		totalUnique: seenAll.size,
		band: bandOf(knownRatio, unknownUnique, queuedUnique)
	};
}

/** Measures comprehension progress for every text in a library, keyed by `text.id`. */
export function measureLibraryProgress(
	texts: readonly Pick<ReadingText, 'id' | 'segments'>[],
	items: readonly KnowledgeItem[],
	knownTerms: readonly string[],
	targetTag?: string
): Map<string, TextProgress> {
	const index = buildProgressIndex(items, knownTerms, targetTag);
	const out = new Map<string, TextProgress>();
	for (const text of texts) {
		out.set(text.id, measureSegments(text.segments, index));
	}
	return out;
}

/**
 * Higher means a better watch/read right now: peaks at {@link SWEET_SPOT}
 * (85% known), keeps learnable stretch texts ahead of already-mastered items
 * (which tend to be boring to rewatch), and puts empty texts last.
 */
export function recommendationScore(progress: TextProgress | undefined): number {
	if (!progress || progress.totalTokens === 0) return -2;
	if (progress.band === 'mastered') {
		// Mastered items rank below learnable material, ordered slightly toward
		// the least-saturated of them.
		return -1 + (1 - progress.knownRatio);
	}
	return 1 - Math.abs(progress.knownRatio - SWEET_SPOT);
}

/**
 * Picks the single best text to watch or read right now from `texts`, or
 * `undefined` when every text is empty or already mastered.
 */
export function recommendText<T extends Pick<ReadingText, 'id'>>(
	texts: readonly T[],
	progress: ReadonlyMap<string, TextProgress>
): { text: T; progress: TextProgress } | undefined {
	let best: { text: T; progress: TextProgress; score: number } | undefined;
	for (const text of texts) {
		const p = progress.get(text.id);
		if (!p || p.totalTokens === 0 || p.band === 'mastered') continue;
		const score = recommendationScore(p);
		if (!best || score > best.score) {
			best = { text, progress: p, score };
		}
	}
	return best ? { text: best.text, progress: best.progress } : undefined;
}
