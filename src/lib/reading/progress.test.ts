import { describe, expect, it } from 'vitest';

import { card } from '$lib/srs/memory.testing';
import type { KnowledgeItem } from '$lib/types';

import {
	MASTERED_FLOOR,
	READY_FLOOR,
	SWEET_SPOT,
	bandOf,
	measureLibraryProgress,
	progressMeter,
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

describe('progressMeter', () => {
	it('distinguishes learnt, queued, and unknown words honestly', () => {
		const items = [item('我', 3), item('喜欢', 1), item('喝茶', 0)];
		const measure = progressMeter(items, ['的'], 'zh');
		// 我 喜欢 喝茶 ， 我 的 猫 喜欢 喝茶 。 is 8 words: 5 known, 2 queued, 猫 unknown.
		expect(measure([{ text: '我喜欢喝茶，我的猫喜欢喝茶。' }])).toEqual({
			knownRatio: 5 / 8,
			queuedRatio: 2 / 8,
			percent: 63,
			unknownUnique: 1,
			queuedUnique: 1,
			band: 'stretch'
		});
	});

	it('ignores punctuation, numbers, and other scripts when the target is given', () => {
		const measure = progressMeter([item('你好', 2)], [], 'zh');
		expect(measure([{ text: '[BGM] 123 你好！OK 世界' }])).toMatchObject({
			percent: 50,
			unknownUnique: 1
		});
	});

	it('treats a homograph as known if any card with that spelling has been reviewed', () => {
		const items = [item('长', 0), { ...item('长', 4), id: 'id-chang-2' }];
		expect(progressMeter(items, [], 'zh')([{ text: '长' }])).toMatchObject({
			knownRatio: 1,
			queuedRatio: 0
		});
	});

	it('works for spaced scripts, and has nothing to say about a text with no words', () => {
		const measure = progressMeter([item('hola', 2), item('mundo', 0)], ['el'], 'es');
		expect(measure([{ text: 'Hola el mundo nuevo!' }])).toMatchObject({
			knownRatio: 0.5,
			queuedRatio: 0.25,
			unknownUnique: 1
		});
		expect(measure([{ text: '123 !!!' }])).toBeUndefined();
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

		const score = (id: string) => recommendationScore(map.get(id)!);
		expect(score('sweet')).toBeGreaterThan(score('stretch'));
		expect(score('stretch')).toBeGreaterThan(score('hard'));
		expect(score('hard')).toBeGreaterThan(score('mastered'));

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
