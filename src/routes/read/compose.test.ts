import { describe, expect, it } from 'vitest';

import type { TextProgress } from '$lib/reading';
import type { ReadingText } from '$lib/types';

import {
	EXCERPT_CHARS,
	SOURCE_NAMES,
	TITLE_CHARS,
	baseName,
	clock,
	duration,
	excerpt,
	extent,
	firstLine,
	isVideo,
	libraryHref,
	showFrom,
	shown,
	sortFrom,
	sortTexts,
	sourceOf,
	tabFrom
} from './compose';

describe('firstLine', () => {
	it('takes the first non-blank line of the first segment', () => {
		expect(firstLine([{ text: '\n  Hello there \nmore' }, { text: 'later' }])).toBe('Hello there');
	});

	it('is empty for no segments', () => {
		expect(firstLine([])).toBe('');
	});

	it('cuts a long line to a label', () => {
		const label = firstLine([{ text: '字'.repeat(TITLE_CHARS + 5) }]);
		expect([...label]).toHaveLength(TITLE_CHARS + 1);
		expect(label.endsWith('…')).toBe(true);
	});
});

describe('extent', () => {
	it('counts cues as lines and prose as paragraphs', () => {
		expect(extent([{ text: 'a', start: 0, end: 1 }])).toBe('1 line');
		expect(extent([{ text: 'a' }, { text: 'b' }])).toBe('2 paragraphs');
	});
});

describe('clock', () => {
	it('writes minutes, and hours only when needed', () => {
		expect(clock(65_000)).toBe('1:05');
		expect(clock(3_723_000)).toBe('1:02:03');
	});
});

describe('baseName', () => {
	it('drops only the extension', () => {
		expect(baseName('ep.01.srt')).toBe('ep.01');
		expect(baseName('notes')).toBe('notes');
	});
});

describe('tabFrom', () => {
	it('names the three drawers', () => {
		expect(tabFrom('video')).toBe('video');
		expect(tabFrom('text')).toBe('text');
		expect(tabFrom('write')).toBe('write');
		expect(tabFrom('textbook')).toBe('textbook');
	});

	it('is closed with no tab or an unknown one', () => {
		expect(tabFrom(null)).toBeUndefined();
		expect(tabFrom('')).toBeUndefined();
		expect(tabFrom('nonsense')).toBeUndefined();
	});
});

describe('showFrom', () => {
	it('names the two filters and shows everything otherwise', () => {
		expect(showFrom('videos')).toBe('videos');
		expect(showFrom('texts')).toBe('texts');
		expect(showFrom(null)).toBe('all');
		expect(showFrom('all')).toBe('all');
		expect(showFrom('nonsense')).toBe('all');
	});
});

describe('sortFrom', () => {
	it('names the comprehension sorts and defaults to recent', () => {
		expect(sortFrom('recommended')).toBe('recommended');
		expect(sortFrom('easiest')).toBe('easiest');
		expect(sortFrom('hardest')).toBe('hardest');
		expect(sortFrom(null)).toBe('recent');
		expect(sortFrom('recent')).toBe('recent');
		expect(sortFrom('nonsense')).toBe('recent');
	});
});

describe('libraryHref', () => {
	it('leaves the defaults out', () => {
		expect(libraryHref(undefined, 'all')).toBe('/read');
		expect(libraryHref(undefined, 'all', 'recent')).toBe('/read');
	});

	it('carries the drawer, filter and sort independently', () => {
		expect(libraryHref('text', 'all')).toBe('/read?tab=text');
		expect(libraryHref(undefined, 'videos')).toBe('/read?show=videos');
		expect(libraryHref(undefined, 'all', 'recommended')).toBe('/read?sort=recommended');
		expect(libraryHref('write', 'texts', 'easiest')).toBe(
			'/read?tab=write&show=texts&sort=easiest'
		);
	});

	it('round-trips through the parsers', () => {
		const url = new URL(libraryHref('video', 'texts', 'hardest'), 'https://sapling.test');
		expect(tabFrom(url.searchParams.get('tab'))).toBe('video');
		expect(showFrom(url.searchParams.get('show'))).toBe('texts');
		expect(sortFrom(url.searchParams.get('sort'))).toBe('hardest');
	});
});

describe('sortTexts', () => {
	const makeProgress = (ratio: number, band: TextProgress['band'], total = 20): TextProgress => ({
		totalTokens: total,
		knownTokens: Math.round(ratio * total),
		queuedTokens: 0,
		knownRatio: ratio,
		trackedRatio: ratio,
		percent: Math.round(ratio * 100),
		unknownUnique: band === 'mastered' ? 0 : 4,
		queuedUnique: 0,
		totalUnique: total,
		band
	});

	const rows = [{ id: 'done' }, { id: 'hard' }, { id: 'sweet' }, { id: 'empty' }];
	const map = new Map<string, TextProgress>([
		['done', makeProgress(1, 'mastered')],
		['hard', makeProgress(0.3, 'hard')],
		['sweet', makeProgress(0.85, 'ready')],
		['empty', makeProgress(0, 'hard', 0)]
	]);

	it('keeps incoming order for recent', () => {
		expect(sortTexts(rows, map, 'recent').map((r) => r.id)).toEqual([
			'done',
			'hard',
			'sweet',
			'empty'
		]);
	});

	it('orders by best match, easiest, and hardest with empty texts last', () => {
		expect(sortTexts(rows, map, 'recommended').map((r) => r.id)).toEqual([
			'sweet',
			'hard',
			'done',
			'empty'
		]);
		expect(sortTexts(rows, map, 'easiest').map((r) => r.id)).toEqual([
			'done',
			'sweet',
			'hard',
			'empty'
		]);
		expect(sortTexts(rows, map, 'hardest').map((r) => r.id)).toEqual([
			'hard',
			'sweet',
			'done',
			'empty'
		]);
	});
});

describe('the filter', () => {
	type Shelved = Pick<ReadingText, 'id' | 'media'>;
	const youtube: Shelved = { id: 'a', media: [{ kind: 'youtube', videoId: 'dQw4w9WgXcQ' }] };
	const prose: Shelved = { id: 'b', media: undefined };
	const file: Shelved = { id: 'c', media: [{ kind: 'file', name: 'ep1.mp4' }] };
	const texts = [youtube, prose, file];

	it('counts a YouTube link and a file alike as a video', () => {
		expect(isVideo(youtube)).toBe(true);
		expect(isVideo(file)).toBe(true);
		expect(isVideo(prose)).toBe(false);
	});

	it('keeps the order it was given', () => {
		expect(shown(texts, 'all').map((text) => text.id)).toEqual(['a', 'b', 'c']);
		expect(shown(texts, 'videos').map((text) => text.id)).toEqual(['a', 'c']);
		expect(shown(texts, 'texts').map((text) => text.id)).toEqual(['b']);
	});

	it('is empty when nothing matches', () => {
		expect(shown([prose], 'videos')).toEqual([]);
	});
});

describe('sourceOf', () => {
	it('names the recording first, else where the text came from', () => {
		expect(sourceOf({ source: 'imported', media: [{ kind: 'youtube', videoId: 'x' }] })).toBe(
			'youtube'
		);
		expect(sourceOf({ source: 'imported', media: [{ kind: 'file', name: 'a.mp4' }] })).toBe('file');
		expect(
			sourceOf({
				source: 'imported',
				media: [
					{ kind: 'file', name: 'a.mp4' },
					{ kind: 'youtube', videoId: 'x' }
				]
			})
		).toBe('youtube');
		expect(sourceOf({ source: 'imported', media: [] })).toBe('imported');
		expect(sourceOf({ source: 'imported' })).toBe('imported');
		expect(sourceOf({ source: 'generated' })).toBe('generated');
	});

	it('has a badge for every kind', () => {
		expect(SOURCE_NAMES).toEqual({
			youtube: 'YouTube',
			file: 'Video file',
			imported: 'Imported',
			generated: 'Written'
		});
	});
});

describe('excerpt', () => {
	it('runs the segments together with whitespace collapsed', () => {
		expect(excerpt([{ text: '  First\n\nline. ' }, { text: '' }, { text: 'Second.' }])).toBe(
			'First line. Second.'
		);
	});

	it('cuts at the limit without an ellipsis', () => {
		const cut = excerpt([{ text: 'ab cd' }, { text: 'efgh' }], 7);
		expect(cut).toBe('ab cd e');
	});

	it('counts code points, so a long CJK text is cut at a character', () => {
		const cut = excerpt([{ text: '𠀀'.repeat(EXCERPT_CHARS + 10) }]);
		expect([...cut]).toHaveLength(EXCERPT_CHARS);
	});

	it('does not end on the space between two segments', () => {
		expect(excerpt([{ text: 'abc' }, { text: 'def' }], 4)).toBe('abc');
	});

	it('is empty for no text', () => {
		expect(excerpt([])).toBe('');
	});
});

describe('duration', () => {
	it('is the last timed end on the clock', () => {
		expect(
			duration([
				{ text: 'a', start: 0, end: 1_000 },
				{ text: 'b', start: 60_000, end: 65_000 }
			])
		).toBe('1:05');
	});

	it('skips an untimed segment at the end', () => {
		expect(duration([{ text: 'a', start: 0, end: 3_723_000 }, { text: 'b' }])).toBe('1:02:03');
	});

	it('is undefined for prose', () => {
		expect(duration([{ text: 'a' }, { text: 'b' }])).toBeUndefined();
		expect(duration([])).toBeUndefined();
	});
});
