import { describe, expect, it } from 'vitest';

import type { Clip, QueuedCard } from '$lib/types';

import { clipPicker, countsOf, formatInterval, gradeForKey, markTerm, shows } from './review';

const MINUTE = 60_000;
const DAY = 24 * 60 * MINUTE;

describe('the review screen', () => {
	it('maps keys 1–4 to Again to Easy and nothing else', () => {
		expect([1, 2, 3, 4].map((n) => gradeForKey(String(n)))).toEqual([1, 2, 3, 4]);
		expect(gradeForKey('5')).toBeUndefined();
		expect(gradeForKey(' ')).toBeUndefined();
	});

	it("adds the back's faces to the front's once turned over", () => {
		const card: QueuedCard = {
			card: 'read:w',
			template: 'read',
			queue: 'new',
			item: { id: 'w', kind: 'vocab', term: 't', meaning: 'm', introducedAt: 0 },
			front: ['term'],
			back: ['meaning'],
			intervals: []
		};
		expect([shows(card, 'term', false), shows(card, 'meaning', false)]).toEqual([true, false]);
		expect([shows(card, 'term', true), shows(card, 'meaning', true)]).toEqual([true, true]);
	});

	it('says an interval the way a grade button does', () => {
		expect(formatInterval(0, 0)).toBe('<1m');
		expect(formatInterval(10 * MINUTE, 0)).toBe('10m');
		expect(formatInterval(5 * 60 * MINUTE, 0)).toBe('5h');
		expect(formatInterval(3 * DAY, 0)).toBe('3d');
		expect(formatInterval(70 * DAY, 0)).toBe('2mo');
		expect(formatInterval(400 * DAY, 0)).toBe('1.1y');
	});

	it('picks one clip per term and answers it again, front, back and after an undo', async () => {
		const found = ['a', 'b', 'c'].map((textId): Clip => ({
			textId,
			title: textId,
			videoId: 'v',
			start: 0,
			end: 1,
			text: textId
		}));
		const asked: string[] = [];
		let draw = 0;
		const pick = clipPicker(
			async (term) => {
				asked.push(term);
				return found;
			},
			() => [0.5, 0.999][draw++ % 2]
		);
		const first = await pick('猫');
		expect(first?.textId).toBe('b');
		expect((await pick('猫'))?.textId).toBe('b');
		expect(asked).toEqual(['猫']);
		expect((await pick('狗'))?.textId).toBe('c');
	});

	it('reads nothing found and a failed lookup as no clip', async () => {
		expect(await clipPicker(async () => [])('猫')).toBeUndefined();
		const pick = clipPicker(async () => {
			throw new Error('gone');
		});
		expect(await pick('猫')).toBeUndefined();
	});

	it('marks the tokens that spell the word, whatever their case', () => {
		const tokens = [
			{ text: 'I ', reading: null },
			{ text: 'Gato', reading: null },
			{ text: ' and a gatos', reading: null }
		];
		expect(markTerm(tokens, 'gato').map((t) => t.marked)).toEqual([false, true, false]);
	});
});

describe("a deck's counts line", () => {
	it('reads due and new while nothing is held back', () => {
		expect(countsOf({ due: 3, owed: 3, new: 5 })).toEqual([
			{ value: 3, label: 'due', kind: 'due' },
			{ value: 5, label: 'new', kind: 'new' }
		]);
	});

	it('reads today and owed while a review cap holds cards back', () => {
		expect(countsOf({ due: 50, owed: 212, new: 0 })).toEqual([
			{ value: 50, label: 'today', kind: 'due' },
			{ value: 212, label: 'owed', kind: 'owed' }
		]);
	});
});
