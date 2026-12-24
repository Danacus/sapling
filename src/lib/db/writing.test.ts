import { beforeEach, describe, expect, it } from 'vitest';

import { getItem, recordWriting, reviewCard, setReviewSettings, writingSession } from '$lib/db';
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
			term: '学生',
			meaning: 'student',
			introducedAt: T0
		}
	]);
	// One Easy review puts a new `read` card past a week's stability.
	await reviewCard('read:w1', 4, 3000);
	// 生 is one shape, so only stroke writing asks it.
	await setReviewSettings({
		templates: {},
		decks: { writing: { newPerDay: 5, strokes: true } }
	});
	now = T0 + 86_400_000;
});

describe('writing', () => {
	it('offers the characters of a stable word inside it, built where they have parts', async () => {
		const session = await writingSession();
		expect(session.map((card) => [card.character, card.build?.layout, card.prompt.word])).toEqual([
			['学', '⿱⿱⺍冖子', '学生'],
			['生', undefined, '学生']
		]);
	});

	it('files a practice as the character’s own card, never the word’s', async () => {
		const word = await getItem('w1');
		const { reviewId } = await recordWriting({
			template: 'build',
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
			"SELECT subject, level, reviews FROM cards WHERE template = 'build'"
		);
		expect(folded).toEqual([{ subject: '学', level: 1, reviews: 1 }]);
		expect(await getItem('w1')).toEqual(word);
		expect((await writingSession()).map((card) => card.character)).toEqual(['生']);
	});

	it('refuses anything but one Han character', async () => {
		await expect(
			recordWriting({
				template: 'build',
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
