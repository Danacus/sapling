import { describe, expect, it } from 'vitest';

import type { Clip, QueuedCard } from '$lib/types';

import {
	clipPicker,
	countsOf,
	durationOf,
	formatInterval,
	gradeForKey,
	markTerm,
	nextCard,
	pickClip
} from './review';

const MINUTE = 60_000;
const DAY = 24 * 60 * MINUTE;

function queued(card: string): QueuedCard {
	return {
		card,
		template: 'read',
		queue: 'new',
		item: { id: card, kind: 'vocab', term: 't', meaning: 'm', introducedAt: 0 },
		front: ['term'],
		back: ['meaning'],
		intervals: [MINUTE, 6 * MINUTE, 10 * MINUTE, 3 * DAY]
	};
}

describe('the review screen', () => {
	it('maps keys 1–4 to Again to Easy and nothing else', () => {
		expect([1, 2, 3, 4].map((n) => gradeForKey(String(n)))).toEqual([1, 2, 3, 4]);
		expect(gradeForKey('5')).toBeUndefined();
		expect(gradeForKey(' ')).toBeUndefined();
	});

	it('shows a card put back by an undo before the queue, and skips what this session skipped', () => {
		const queue = [queued('listen:a'), queued('read:b')];
		expect(nextCard(queue, new Set())?.card).toBe('listen:a');
		expect(nextCard(queue, new Set(['listen:a']))?.card).toBe('read:b');
		expect(nextCard(queue, new Set(), queued('read:z'))?.card).toBe('read:z');
		expect(nextCard([], new Set())).toBeUndefined();
	});

	it('says an interval the way a grade button does', () => {
		expect(formatInterval(0, 0)).toBe('<1m');
		expect(formatInterval(10 * MINUTE, 0)).toBe('10m');
		expect(formatInterval(5 * 60 * MINUTE, 0)).toBe('5h');
		expect(formatInterval(3 * DAY, 0)).toBe('3d');
		expect(formatInterval(70 * DAY, 0)).toBe('2mo');
		expect(formatInterval(400 * DAY, 0)).toBe('1.1y');
	});

	it('caps a review at a minute', () => {
		expect(durationOf(0, 5_000)).toBe(5_000);
		expect(durationOf(0, 5 * MINUTE)).toBe(MINUTE);
		expect(durationOf(10, 0)).toBe(0);
	});

	it('picks one of the found clips at random, and nothing from nothing', () => {
		const clip = (textId: string): Clip => ({
			textId,
			title: 'A video',
			videoId: 'v',
			start: 0,
			end: 1_000,
			text: 'a line'
		});
		const found = [clip('a'), clip('b'), clip('c')];
		expect(pickClip(found, () => 0)?.textId).toBe('a');
		expect(pickClip(found, () => 0.5)?.textId).toBe('b');
		expect(pickClip(found, () => 0.999)?.textId).toBe('c');
		expect(pickClip([], () => 0.5)).toBeUndefined();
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

	it('reads a failed lookup as no clip', async () => {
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
