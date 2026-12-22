import { beforeEach, describe, expect, it } from 'vitest';

import { getItem, recordWriting, reviewCard, writingSession } from '$lib/db';
import { setBackendForTesting } from './backend';
import { makeTestBackend, type TestBackend, upsertItems } from './backend.testing';

const T0 = 1_710_000_000_000;
let now = T0;
let store: TestBackend;

beforeEach(async () => {
	now = T0;
	store = await makeTestBackend('dev-test', () => now);
	setBackendForTesting(store);
	await upsertItems([
		{
			id: 'w1',
			kind: 'vocab',
			term: '学生',
			meaning: 'student',
			introducedAt: T0
		}
	]);
	// One Easy review puts a new `read` card past a week's stability.
	await reviewCard('read:w1', 4, 3000);
	now = T0 + 86_400_000;
});

describe('writing', () => {
	it('offers the characters of a stable word, inside it', async () => {
		const session = await writingSession();
		expect(session.map((card) => [card.character, card.isNew, card.prompt.word])).toEqual([
			['学', true, '学生'],
			['生', true, '学生']
		]);
	});

	it('files a practice as the character’s own card, never the word’s', async () => {
		const word = await getItem('w1');
		const { reviewId } = await recordWriting({
			character: '学',
			level: 0,
			mistakes: 0,
			hinted: false,
			itemId: 'w1',
			word: '学生',
			durationMs: 4000
		});
		expect(reviewId).toBeTruthy();
		const folded = await store.query(
			"SELECT subject, level, reviews FROM cards WHERE template = 'write'"
		);
		expect(folded).toEqual([{ subject: '学', level: 1, reviews: 1 }]);
		expect(await getItem('w1')).toEqual(word);
		expect((await writingSession()).map((card) => card.character)).toEqual(['生']);
	});

	it('refuses anything but one Han character', async () => {
		await expect(
			recordWriting({
				character: '学生',
				level: 0,
				mistakes: 0,
				hinted: false,
				itemId: 'w1',
				word: '学生',
				durationMs: 0
			})
		).rejects.toThrow();
	});
});
