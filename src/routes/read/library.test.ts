import { describe, expect, it } from 'vitest';

import type { TextProgress } from '$lib/reading';
import type { ReadingText } from '$lib/types';

import {
	isVideo,
	libraryHref,
	shown,
	sortTexts,
	viewFrom,
	type LibraryView,
	type Sort
} from './library';

const read = (query: string) => viewFrom(new URLSearchParams(query));

describe('the URL', () => {
	it('is a closed drawer over everything, newest first, when it says nothing known', () => {
		const plain = { tab: undefined, show: 'all', sort: 'recent' };
		expect(read('')).toEqual(plain);
		expect(read('tab=nonsense&show=nonsense&sort=nonsense')).toEqual(plain);
	});

	it('leaves the defaults out', () => {
		expect(libraryHref({ show: 'all', sort: 'recent' })).toBe('/read');
		expect(libraryHref({ tab: 'text', show: 'all', sort: 'recent' })).toBe('/read?tab=text');
	});

	it('round-trips every drawer, filter and sort', () => {
		for (const tab of [undefined, 'video', 'text', 'textbook', 'write'] as const) {
			for (const show of ['all', 'videos', 'texts'] as const) {
				for (const sort of ['recent', 'recommended', 'easiest', 'hardest'] as const) {
					const view: LibraryView = { tab, show, sort };
					expect(viewFrom(new URL(libraryHref(view), 'https://sapling.test').searchParams)).toEqual(
						view
					);
				}
			}
		}
	});
});

describe('sortTexts', () => {
	const progress = (knownRatio: number, band: TextProgress['band']): TextProgress => ({
		knownRatio,
		queuedRatio: 0,
		percent: Math.round(knownRatio * 100),
		unknownUnique: band === 'mastered' ? 0 : 4,
		queuedUnique: 0,
		band
	});
	const rows = ['empty', 'done', 'hard', 'sweet'].map((id) => ({ id }));
	const map = new Map([
		['done', progress(1, 'mastered')],
		['hard', progress(0.3, 'hard')],
		['sweet', progress(0.85, 'ready')]
	]);

	it.each<[Sort, string[]]>([
		['recent', ['empty', 'done', 'hard', 'sweet']],
		['recommended', ['sweet', 'hard', 'done', 'empty']],
		['easiest', ['done', 'sweet', 'hard', 'empty']],
		['hardest', ['hard', 'sweet', 'done', 'empty']]
	])('orders by %s, with a text that has no words last', (sort, expected) => {
		expect(sortTexts(rows, map, sort).map((row) => row.id)).toEqual(expected);
	});
});

describe('the filter', () => {
	type Shelved = Pick<ReadingText, 'id' | 'media'>;
	const youtube: Shelved = { id: 'a', media: [{ kind: 'youtube', videoId: 'dQw4w9WgXcQ' }] };
	const prose: Shelved = { id: 'b', media: undefined };
	const file: Shelved = { id: 'c', media: [{ kind: 'file', name: 'ep1.mp4' }] };
	const texts = [youtube, prose, file];

	it('counts a YouTube link and a file alike as a video', () => {
		expect(texts.map(isVideo)).toEqual([true, false, true]);
	});

	it('keeps the order it was given', () => {
		expect(shown(texts, 'all').map((text) => text.id)).toEqual(['a', 'b', 'c']);
		expect(shown(texts, 'videos').map((text) => text.id)).toEqual(['a', 'c']);
		expect(shown(texts, 'texts').map((text) => text.id)).toEqual(['b']);
	});
});
