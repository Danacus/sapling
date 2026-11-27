/**
 * Character writing through the repositories, against a real store: a
 * session is offered from the stable words, a practice files the character's
 * own card, and the word it was asked inside does not move.
 */
import { beforeEach, describe, expect, it } from 'vitest';

import {
	getCharacters,
	getItem,
	recordCharacterPractice,
	updateItemAfterReview,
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
			introducedAt: T0,
			fsrsCard: null,
			history: []
		}
	]);
	// One Easy review puts a new card past a week's stability.
	await updateItemAfterReview('w1', { at: T0 + 1000, grade: 4 });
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
		const folded = await recordCharacterPractice({
			character: '学',
			level: 0,
			mistakes: 0,
			hinted: false,
			itemId: 'w1',
			word: '学生'
		});
		expect(folded).toMatchObject({ character: '学', level: 1, reviewCount: 1 });
		expect(await getCharacters()).toHaveLength(1);
		expect(await getItem('w1')).toEqual(word);
		expect((await writingSession()).map((card) => card.character)).toEqual(['生']);
	});

	it('refuses anything but one Han character', async () => {
		await expect(
			recordCharacterPractice({
				character: '学生',
				level: 0,
				mistakes: 0,
				hinted: false,
				itemId: 'w1',
				word: '学生'
			})
		).rejects.toThrow();
	});
});
