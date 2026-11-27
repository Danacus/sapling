/**
 * The engine's play-time writes, against a **real store** — the same WASM
 * SQLite and merge rules the browser runs, in memory: `applyResult` files the
 * result and the serve stamp and never a review, and `applyOverturn` re-verdicts
 * the answer for the difficulty model and moves no card. Practice reads card
 * memory; only Review grades it (`docs/cards.md`).
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import { addToPool, getItem, getPool, getRatings, recentResults } from '$lib/db';
import { setBackendForTesting } from '$lib/db/backend';
import { makeTestBackend, type TestBackend } from '$lib/db/backend.testing';
import type { Challenge } from '$lib/types';

import { applyOverturn, applyResult } from './engine';

const NOW = 1_700_000_000_000;

let store: TestBackend;

beforeEach(async () => {
	store = await makeTestBackend();
	setBackendForTesting(store);
});

/** Adds one item, introduced at {@link NOW} with no reviews. */
async function seed(id: string): Promise<void> {
	await store.commit('itemAdded', {
		id,
		kind: 'vocab',
		term: `term-${id}`,
		meaning: `meaning-${id}`,
		introducedAt: NOW
	});
}

const cloze: Challenge = {
	id: 'c1',
	type: 'cloze',
	direction: 'toTarget',
	sentence: 'Yo ___ un libro.',
	acceptedAnswers: ['leo'],
	translationHint: 'I read a book.',
	itemIds: ['i1', 'i2']
};

/** The single-item cloze most of the tests below grade against. */
const single: Challenge = { ...cloze, itemIds: ['i1'] };

const match: Challenge = {
	id: 'm1',
	type: 'match-pairs',
	direction: 'toNative',
	itemIds: ['i1'],
	pairs: [
		{ a: 'el perro', b: 'the dog' },
		{ a: 'leer', b: 'to read' }
	]
};

const multiCloze: Challenge = {
	id: 'mc1',
	type: 'multi-cloze',
	direction: 'toTarget',
	passage: '___1___ leo. ___2___ bebe.',
	gaps: [
		{ itemId: 'i1', acceptedAnswers: ['Yo'] },
		{ itemId: 'i2', acceptedAnswers: ['Ella'] }
	],
	wordBank: ['Yo', 'Ella', 'Tú', 'nosotros', 'ellos'],
	itemIds: ['i1', 'i2']
};

describe('applyResult', () => {
	it('files the result and the serve stamp in one write, and no review', async () => {
		await seed('i1');
		await addToPool([single], NOW);
		const before = (await getItem('i1'))?.cards;
		const writes = vi.spyOn(store, 'recordAnswer');

		await applyResult(single, { verdict: 'wrong', answerGiven: 'como', shown: 'typed', now: NOW });

		expect(writes).toHaveBeenCalledTimes(1);
		expect((await getItem('i1'))?.cards).toEqual(before);
		expect(await recentResults(1)).toEqual([
			{ challengeId: 'c1', verdict: 'wrong', answerGiven: 'como', at: NOW, shown: 'typed' }
		]);
		expect((await getPool())[0]).toMatchObject({ timesServed: 1, lastServedAt: NOW });
	});

	it('logs a match round without stamping a pool that never held it', async () => {
		await applyResult(match, { verdict: 'correct', answerGiven: 'all', now: NOW });
		expect(await recentResults(1)).toMatchObject([{ challengeId: 'm1', verdict: 'correct' }]);
		expect(await getPool()).toEqual([]);
	});
});

describe('applyOverturn', () => {
	it('logs the answer as overturned, so the difficulty model learns a success', async () => {
		await seed('i1');
		await store.commit('challengeAdded', { challenge: single, generatedAt: NOW - 5000 });
		await applyResult(single, {
			verdict: 'wrong',
			answerGiven: 'como',
			shown: 'typed',
			now: NOW - 1000
		});
		const typedRating = async () =>
			(await getRatings()).find((r) => r.key === 'challenge:cloze/typed')!.value;
		const missed = await typedRating();
		const cards = (await getItem('i1'))?.cards;

		expect(await applyOverturn(single, { answeredAt: NOW - 1000 })).toBe('correct');

		expect(await typedRating()).toBeLessThan(missed);
		expect((await getItem('i1'))?.cards).toEqual(cards);
		expect((await recentResults(1))[0]).toMatchObject({ verdict: 'wrong', at: NOW - 1000 });
	});

	it('counts a composite answer as almost where a gap was almost', async () => {
		const verdict = await applyOverturn(multiCloze, {
			answeredAt: NOW,
			itemVerdicts: [
				{ itemId: 'i1', verdict: 'almost' },
				{ itemId: 'i2', verdict: 'wrong' }
			]
		});
		expect(verdict).toBe('almost');
	});

	it('is a no-op for a match round', async () => {
		const overturns = vi.spyOn(store, 'overturnResult');
		expect(await applyOverturn(match, { answeredAt: NOW })).toBe('correct');
		expect(overturns).not.toHaveBeenCalled();
	});
});
