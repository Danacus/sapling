/**
 * Word selection for a "just-readable" micro-story: builds the prompt's
 * vocabulary from words the learner actually knows (reviewed `read` cards,
 * strongest first, plus legacy known marks) and picks a small handful of
 * weak or lapsing words to weave in naturally — ungraded spaced exposure
 * inside a short, effortless read.
 *
 * Pure and stateless like the rest of `$lib/reading`: never touches the DB.
 */

import type { FocusWord } from '$lib/llm';
import { cardOf, retrievabilityOf, reviewsOf, selectSessionItems, strengthOf } from '$lib/srs';
import type { KnowledgeItem } from '$lib/types';

import { wordKey } from './tokenize';

/** How many weak/learning words a micro-story weaves in — enough to notice, never a bingo card. */
export const MICRO_STORY_FOCUS_WORDS = 4;

/**
 * Below this many reviewed/known words, fall back to including unreviewed
 * garden words in the vocabulary so a brand-new learner still gets a story.
 */
const MIN_KNOWN_VOCAB = 20;

export interface MicroStorySelection {
	/** Terms ordered most-familiar first so the model's cap keeps the strongest words. */
	vocabulary: string[];
	/** Weak, lapsing, or leech words to weave in naturally (at most `maxFocus`). */
	focus: FocusWord[];
	/** Count of genuinely familiar words (`reviews > 0` or legacy known) backing the story. */
	knownCount: number;
}

/**
 * Ranks reviewed `read` cards by how much they benefit from gentle reading
 * reinforcement: leeches first, then cards with lapses, then lowest
 * retrievability / lowest strength.
 */
function weaknessRank(a: KnowledgeItem, b: KnowledgeItem): number {
	const ca = cardOf(a);
	const cb = cardOf(b);
	const leechDiff = Number(Boolean(cb?.leech)) - Number(Boolean(ca?.leech));
	if (leechDiff !== 0) return leechDiff;
	const lapseDiff = (cb?.lapses ?? 0) - (ca?.lapses ?? 0);
	if (lapseDiff !== 0) return lapseDiff;
	const retDiff = retrievabilityOf(a) - retrievabilityOf(b);
	if (Math.abs(retDiff) > 1e-6) return retDiff;
	return strengthOf(a) - strengthOf(b);
}

/**
 * Selects familiar vocabulary + a small set of weak focus words for a
 * just-readable micro-story.
 */
export function selectMicroStoryWords(
	items: readonly KnowledgeItem[],
	knownTerms: readonly string[],
	now: number,
	maxFocus = MICRO_STORY_FOCUS_WORDS
): MicroStorySelection {
	const reviewed = items.filter((item) => reviewsOf(item) > 0);
	const unreviewed = items.filter((item) => reviewsOf(item) === 0);

	// Strongest reviewed words first so the LLM's 400-term window is packed
	// with words the learner reads smoothly without hesitation.
	const familiarItems = [...reviewed].sort((a, b) => strengthOf(b) - strengthOf(a));

	const seen = new Set<string>();
	const vocabulary: string[] = [];
	const push = (term: string): boolean => {
		const trimmed = term.trim();
		const key = wordKey(trimmed);
		if (!key || seen.has(key)) return false;
		seen.add(key);
		vocabulary.push(trimmed);
		return true;
	};

	for (const item of familiarItems) push(item.term);
	for (const term of knownTerms) push(term);
	const knownCount = vocabulary.length;

	if (knownCount < MIN_KNOWN_VOCAB) {
		for (const item of unreviewed) push(item.term);
	}

	const picked: KnowledgeItem[] = [];
	const pickedIds = new Set<string>();
	const addFocus = (item: KnowledgeItem) => {
		if (picked.length >= maxFocus || pickedIds.has(item.id)) return;
		pickedIds.add(item.id);
		picked.push(item);
	};

	for (const item of [...reviewed].sort(weaknessRank)) {
		addFocus(item);
	}
	if (picked.length < maxFocus) {
		const { reviewItems } = selectSessionItems([...items], { now, maxItems: maxFocus * 2 });
		for (const item of reviewItems) addFocus(item);
	}

	return {
		vocabulary,
		focus: picked.map((item) => ({ term: item.term, meaning: item.meaning })),
		knownCount
	};
}
