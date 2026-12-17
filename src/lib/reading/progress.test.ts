import { describe, expect, it } from 'vitest';

import { card } from '$lib/srs/memory.testing';
import type { KnowledgeItem } from '$lib/types';

import {
	MASTERED_FLOOR,
	READY_FLOOR,
	SWEET_SPOT,
	bandOf,
	buildProgressIndex,
	measureLibraryProgress,
	measureSegments,
	recommendText,
	recommendationScore
} from './progress';

function item(term: string, reviews: number): KnowledgeItem {
	return {
		id: `id-${term}`,
		kind: 'vocab',
		term,
		meaning: `meaning of ${term}`,
		introducedAt: 1,
		cards: {
			read: card({
				reviews,
				state: reviews > 0 ? 'review' : 'new',
				strength: reviews > 0 ? 0.5 : 0
			})
		}
	};
}

describe('measureSegments', () => {
	it('distinguishes learnt, queued, and unknown words honestly', () => {
		const items = [
			item('我', 3), // learnt in Review
			item('喜欢', 1), // learnt in Review
			item('喝茶', 0) // in garden, never reviewed yet -> queued
		];
		const index = buildProgressIndex(items, ['的'], 'zh');
		// 我 喜欢 喝茶 ， 我的 猫 喜欢 喝茶 。
		// tokens: 我(known), 喜欢(known), 喝茶(queued), 我(known), 的(known), 猫(unknown), 喜欢(known), 喝茶(queued)
		// total = 8, known = 5 (62.5% -> 63%), queued = 2, unknown = 1 (猫)
		const progress = measureSegments([{ text: '我喜欢喝茶，我的猫喜欢喝茶。' }], index);

		expect(progress.totalTokens).toBe(8);
		expect(progress.knownTokens).toBe(5);
		expect(progress.queuedTokens).toBe(2);
		expect(progress.percent).toBe(63);
		expect(progress.unknownUnique).toBe(1);
		expect(progress.queuedUnique).toBe(1);
		expect(progress.totalUnique).toBe(5);
		expect(progress.band).toBe('stretch');
	});

	it('ignores punctuation, numbers, and non-target-script words when targetTag is given', () => {
		const index = buildProgressIndex([item('你好', 2)], [], 'zh');
		const progress = measureSegments([{ text: '[BGM] 123 你好！OK 世界' }], index);

		// Only 你好 and 世界 are target-script words
		expect(progress.totalTokens).toBe(2);
		expect(progress.knownTokens).toBe(1);
		expect(progress.unknownUnique).toBe(1);
		expect(progress.percent).toBe(50);
	});

	it('treats a homograph as known if any card with that spelling has been reviewed', () => {
		const items = [item('长', 0), { ...item('长', 4), id: 'id-chang-2' }];
		const index = buildProgressIndex(items, [], 'zh');
		const progress = measureSegments([{ text: '长' }], index);
		expect(progress.knownTokens).toBe(1);
		expect(progress.queuedTokens).toBe(0);
	});

	it('works for spaced scripts and handles empty texts cleanly', () => {
		const index = buildProgressIndex([item('hola', 2), item('mundo', 0)], ['el'], 'es');
		const progress = measureSegments([{ text: 'Hola el mundo nuevo!' }], index);
		expect(progress.totalTokens).toBe(4);
		expect(progress.knownTokens).toBe(2);
		expect(progress.queuedTokens).toBe(1);
		expect(progress.unknownUnique).toBe(1);

		const empty = measureSegments([{ text: '123 !!!' }], index);
		expect(empty.totalTokens).toBe(0);
		expect(empty.percent).toBe(0);
	});
});

describe('bandOf & recommendationScore', () => {
	it('classifies texts into mastered, ready, stretch, and hard', () => {
		expect(bandOf(MASTERED_FLOOR, 1, 0)).toBe('mastered');
		expect(bandOf(0.8, 0, 0)).toBe('mastered');
		expect(bandOf(READY_FLOOR, 3, 0)).toBe('ready');
		expect(bandOf(0.6, 5, 0)).toBe('stretch');
		expect(bandOf(0.2, 10, 0)).toBe('hard');
	});

	it('prefers the 85% sweet spot and puts mastered texts behind learnable ones', () => {
		const items = Array.from({ length: 20 }, (_, i) => item(`w${i}`, 2));
		// Build texts with exact known ratios:
		// mastered: 100% known (20/20)
		// sweet: 85% known (17/20)
		// stretch: 60% known (12/20)
		// hard: 20% known (4/20)
		const makeText = (id: string, knownCount: number) => ({
			id,
			segments: [
				{
					text: [
						...Array.from({ length: knownCount }, (_, i) => `w${i}`),
						...Array.from({ length: 20 - knownCount }, (_, i) => `u${i}`)
					].join(' ')
				}
			]
		});

		const texts = [
			makeText('mastered', 20),
			makeText('hard', 4),
			makeText('sweet', Math.round(20 * SWEET_SPOT)),
			makeText('stretch', 12)
		];
		const map = measureLibraryProgress(texts, items, [], 'en');

		expect(recommendationScore(map.get('sweet'))).toBeGreaterThan(
			recommendationScore(map.get('stretch'))
		);
		expect(recommendationScore(map.get('stretch'))).toBeGreaterThan(
			recommendationScore(map.get('hard'))
		);
		expect(recommendationScore(map.get('hard'))).toBeGreaterThan(
			recommendationScore(map.get('mastered'))
		);

		const pick = recommendText(texts, map);
		expect(pick?.text.id).toBe('sweet');
	});

	it('returns undefined when everything is mastered or empty', () => {
		const items = [item('hola', 2)];
		const texts = [{ id: 'a', segments: [{ text: 'hola' }] }];
		const map = measureLibraryProgress(texts, items, [], 'es');
		expect(recommendText(texts, map)).toBeUndefined();
	});
});
