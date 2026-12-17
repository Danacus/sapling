import { describe, expect, it } from 'vitest';

import { card } from '$lib/srs/memory.testing';
import type { KnowledgeItem } from '$lib/types';

import { MICRO_STORY_FOCUS_WORDS, selectMicroStoryWords } from './story';

const NOW = Date.UTC(2026, 5, 1);

function word(
	id: string,
	term: string,
	overrides: Partial<ReturnType<typeof card>> = {}
): KnowledgeItem {
	return {
		id,
		kind: 'vocab',
		term,
		meaning: `meaning of ${term}`,
		introducedAt: NOW,
		cards: {
			read: card(overrides)
		}
	};
}

describe('selectMicroStoryWords', () => {
	it('packs vocabulary with strongest reviewed words and legacy known marks first', () => {
		const items = [
			word('weak', '弱', { reviews: 2, strength: 0.2, retrievability: 0.5 }),
			word('solid', '强', { reviews: 8, strength: 0.9, retrievability: 0.98 }),
			word('mid', '中', { reviews: 4, strength: 0.55, retrievability: 0.85 }),
			word('unseen', '新', { reviews: 0, state: 'new', strength: 0, retrievability: 0 })
		];
		// Add enough known terms to pass the 20-word floor so unreviewed words stay out.
		const knownTerms = Array.from({ length: 20 }, (_, i) => `词${i}`);
		const result = selectMicroStoryWords(items, knownTerms, NOW);

		expect(result.knownCount).toBe(23);
		expect(result.vocabulary.slice(0, 3)).toEqual(['强', '中', '弱']);
		expect(result.vocabulary).not.toContain('新');
	});

	it('falls back to unreviewed words when the learner has a small garden', () => {
		const items = [
			word('a', '猫', { reviews: 1, strength: 0.3 }),
			word('b', '狗', { reviews: 0, state: 'new', strength: 0 })
		];
		const result = selectMicroStoryWords(items, [], NOW);
		expect(result.knownCount).toBe(1);
		expect(result.vocabulary).toEqual(['猫', '狗']);
	});

	it('prioritises leeches, lapsed cards, and lowest retrievability for focus words', () => {
		const items = [
			word('strong', '好', { reviews: 10, strength: 0.95, retrievability: 0.99, lapses: 0 }),
			word('low-ret', '难', { reviews: 3, strength: 0.3, retrievability: 0.4, lapses: 0 }),
			word('lapsed', '忘', { reviews: 5, strength: 0.4, retrievability: 0.7, lapses: 2 }),
			word('leech', '累', {
				reviews: 8,
				strength: 0.2,
				retrievability: 0.6,
				lapses: 4,
				leech: true
			}),
			word('mid', '中', { reviews: 4, strength: 0.6, retrievability: 0.8, lapses: 0 }),
			word('fading', '慢', { reviews: 2, strength: 0.25, retrievability: 0.3, lapses: 0 })
		];

		const result = selectMicroStoryWords(items, [], NOW);
		expect(result.focus).toHaveLength(MICRO_STORY_FOCUS_WORDS);
		expect(result.focus.map((f) => f.term)).toEqual(['累', '忘', '慢', '难']);
	});

	it('handles an empty garden cleanly', () => {
		const result = selectMicroStoryWords([], [], NOW);
		expect(result).toEqual({ vocabulary: [], focus: [], knownCount: 0 });
	});
});
