/**
 * The Writing deck through the repositories, against a real store: a session
 * is offered from words whose `read` card is stable, a practice files the
 * character's own `write` card, and the word it was asked inside does not move.
 */
import { beforeEach, describe, expect, it } from 'vitest';

import {
	getCharacters,
	getItem,
	recordWriting,
	reviewCard,
	upsertItems,
	writingSession
} from '$lib/db';
import { setBackendForTesting } from './backend';
import { makeTestBackend } from './backend.testing';

const T0 = 1_710_000_000_000;
let now = T0;

beforeEach(async () => {
	now = T0;
	setBackendForTesting(await makeTestBackend('dev-test', () => now));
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
		const [folded] = await getCharacters();
		expect(folded).toMatchObject({ character: '学', level: 1 });
		expect(folded?.memory.reviews).toBe(1);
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
