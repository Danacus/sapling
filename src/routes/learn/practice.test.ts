import { describe, expect, it } from 'vitest';

import { card } from '$lib/srs/memory.testing';
import type { KnowledgeItem } from '$lib/types';

import { unavailableFor } from './practice';

function word(id: string, reviews: number): KnowledgeItem {
	return {
		id,
		kind: 'vocab',
		term: `term-${id}`,
		meaning: `meaning-${id}`,
		introducedAt: 0,
		cards: { read: card({ reviews }) }
	} as KnowledgeItem;
}

describe('unavailableFor', () => {
	it('sends a learner with no words to a conversation or the assistant, with no retry', () => {
		const why = unavailableFor([], 'ignored', true);
		expect(why.actions.map((a) => a.href)).toEqual(['/converse', '/chat']);
		expect(why.retry).toBe(false);
	});

	it('sends a learner with nothing learnt to Review', () => {
		const why = unavailableFor([word('a', 0)], 'ignored', true);
		expect(why.body).toMatch(/learnt in Review/);
		expect(why.actions).toEqual([{ href: '/review', label: 'Go to Review' }]);
		expect(why.retry).toBe(false);
	});

	it('says new challenges are written once back online, and offers a retry', () => {
		const why = unavailableFor([word('a', 1)], 'ignored', false);
		expect(why.body).toMatch(/offline/);
		expect(why.actions).toEqual([]);
		expect(why.retry).toBe(true);
	});

	it("otherwise gives the stream's own reason with a retry", () => {
		const why = unavailableFor([word('a', 0), word('b', 2)], 'A batch failed.', true);
		expect(why).toEqual({ body: 'A batch failed.', actions: [], retry: true });
	});
});
