import { describe, expect, it } from 'vitest';
import type { CardMemory, CardState, KnowledgeItem } from '$lib/types';
import { card } from '$lib/srs/memory.testing';
import {
	filterWords,
	formatDays,
	formatDue,
	formatRelative,
	toWordRow,
	WORD_FILTERS,
	type WordQuery,
	templatesOf,
	type WordTemplate
} from './view';

const NOW = Date.UTC(2026, 0, 1, 0, 0, 0);
const MINUTE = 60 * 1000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/** One word as a read returns it, its `read` card at `read` (new and unreviewed unless said). */
function item(
	overrides: Partial<KnowledgeItem> = {},
	read: Partial<CardMemory> = { state: 'new', reviews: 0, strength: 0, retrievability: 0 }
): KnowledgeItem {
	return {
		id: 'id',
		term: 'term',
		meaning: 'meaning',
		introducedAt: NOW,
		cards: {
			read: card({ due: undefined, ...read }),
			recall: card({ state: 'new', reviews: 0, entered: false, due: undefined })
		},
		...overrides
	};
}

const queryWords = (
	items: KnowledgeItem[],
	query: WordQuery,
	now: number,
	template?: WordTemplate
) =>
	filterWords(
		items.map((item) => toWordRow(item, now, template)),
		query
	);

const baseQuery: WordQuery = { search: '', sort: 'alpha', dir: 'asc', filter: 'all' };

describe('toWordRow', () => {
	it('reads the chosen card, `read` by default', () => {
		const word = item({}, { state: 'review', due: NOW - DAY, strength: 0.87 });
		const read = toWordRow(word, NOW);
		expect(read.card.strength).toBe(0.87);
		expect(read.due).toBe(true);
		const recall = toWordRow(word, NOW, 'recall');
		expect(recall.card.state).toBe('new');
		expect(recall.due).toBe(false);
	});

	it('reads a card a word does not have as new and not entered', () => {
		const row = toWordRow(item(), NOW, 'listen');
		expect(row.card).toMatchObject({ state: 'new', reviews: 0, entered: false });
		expect(row.due).toBe(false);
	});

	it('is due exactly at its due date and never before its first review', () => {
		expect(toWordRow(item({}, { due: NOW - MINUTE }), NOW).due).toBe(true);
		expect(toWordRow(item({}, { due: NOW + MINUTE }), NOW).due).toBe(false);
		expect(toWordRow(item(), NOW).due).toBe(false);
	});
});

describe('filterWords: filter', () => {
	function stateItem(id: string, state: CardState, due: number, leech = false): KnowledgeItem {
		return item({ id, term: id }, { state, due, leech });
	}

	const items = [
		stateItem('new', 'new', NOW + DAY),
		stateItem('learning', 'learning', NOW + DAY),
		stateItem('review', 'review', NOW - DAY, true),
		stateItem('relearning', 'relearning', NOW + DAY)
	];

	it("'all' keeps everything", () => {
		const rows = queryWords(items, { ...baseQuery, filter: 'all' }, NOW);
		expect(rows.map((r) => r.item.id).sort()).toEqual(['learning', 'new', 'relearning', 'review']);
	});

	it("'due' keeps only rows currently due", () => {
		const rows = queryWords(items, { ...baseQuery, filter: 'due' }, NOW);
		expect(rows.map((r) => r.item.id)).toEqual(['review']);
	});

	it("'leech' keeps only flagged cards", () => {
		const rows = queryWords(items, { ...baseQuery, filter: 'leech' }, NOW);
		expect(rows.map((r) => r.item.id)).toEqual(['review']);
	});

	it('a card state keeps only rows in that state', () => {
		const rows = queryWords(items, { ...baseQuery, filter: 'learning' }, NOW);
		expect(rows.map((r) => r.item.id)).toEqual(['learning']);
	});
});

describe('filterWords: search', () => {
	const items = [
		item({ id: 'a', term: 'Katze', meaning: 'cat', romanization: undefined }),
		item({ id: 'b', term: '猫', meaning: 'cat (jp)', romanization: 'neko' }),
		item({ id: 'c', term: 'Hund', meaning: 'dog' })
	];

	it('empty search matches everything', () => {
		expect(queryWords(items, { ...baseQuery, search: '' }, NOW)).toHaveLength(3);
	});

	it('matches against term, meaning and romanization, case-insensitively and trimmed', () => {
		const ids = (search: string) =>
			queryWords(items, { ...baseQuery, search }, NOW).map((r) => r.item.id);
		expect(ids('Katze')).toEqual(['a']);
		expect(ids('dog')).toEqual(['c']);
		expect(ids('neko')).toEqual(['b']);
		expect(ids('KATZE')).toEqual(['a']);
		expect(ids('  katze  ')).toEqual(['a']);
		expect(ids('undefined')).toEqual([]);
	});
});

describe('filterWords: sort', () => {
	it('sorts by strength, flipping with dir', () => {
		const items = [
			item({ id: 'weak', term: 'weak' }),
			item({ id: 'strong', term: 'strong' }, { strength: 1, due: NOW + 30 * DAY })
		];
		const asc = queryWords(items, { ...baseQuery, sort: 'strength', dir: 'asc' }, NOW);
		expect(asc.map((r) => r.item.id)).toEqual(['weak', 'strong']);
		const desc = queryWords(items, { ...baseQuery, sort: 'strength', dir: 'desc' }, NOW);
		expect(desc.map((r) => r.item.id)).toEqual(['strong', 'weak']);
	});

	it('sorts by due, a card never reviewed last in either direction', () => {
		const items = [
			item({ id: 'later', term: 'later' }, { due: NOW + DAY }),
			item({ id: 'sooner', term: 'sooner' }, { due: NOW - DAY }),
			item({ id: 'never', term: 'never' })
		];
		const asc = queryWords(items, { ...baseQuery, sort: 'due', dir: 'asc' }, NOW);
		expect(asc.map((r) => r.item.id)).toEqual(['sooner', 'later', 'never']);
		const desc = queryWords(items, { ...baseQuery, sort: 'due', dir: 'desc' }, NOW);
		expect(desc.map((r) => r.item.id)).toEqual(['later', 'sooner', 'never']);
	});

	it('sorts by the chosen template', () => {
		const items = [
			item({ id: 'a', term: 'a', cards: { recall: card({ stability: 9 }) } }),
			item({ id: 'b', term: 'b', cards: { recall: card({ stability: 2 }) } })
		];
		const rows = queryWords(items, { ...baseQuery, sort: 'stability', dir: 'asc' }, NOW, 'recall');
		expect(rows.map((r) => r.item.id)).toEqual(['b', 'a']);
	});

	it('sorts alpha by term via localeCompare, flipping with dir', () => {
		const items = [
			item({ id: 'z', term: 'zebra' }),
			item({ id: 'a', term: 'apple' }),
			item({ id: 'm', term: 'mango' })
		];
		const asc = queryWords(items, { ...baseQuery, sort: 'alpha', dir: 'asc' }, NOW);
		expect(asc.map((r) => r.item.id)).toEqual(['a', 'm', 'z']);
		const desc = queryWords(items, { ...baseQuery, sort: 'alpha', dir: 'desc' }, NOW);
		expect(desc.map((r) => r.item.id)).toEqual(['z', 'm', 'a']);
	});

	it('breaks ties deterministically by term then id, regardless of dir', () => {
		const items = [item({ id: 'b', term: 'same' }), item({ id: 'a', term: 'same' })];
		const asc = queryWords(items, { ...baseQuery, sort: 'strength', dir: 'asc' }, NOW);
		expect(asc.map((r) => r.item.id)).toEqual(['a', 'b']);
		const desc = queryWords(items, { ...baseQuery, sort: 'strength', dir: 'desc' }, NOW);
		expect(desc.map((r) => r.item.id)).toEqual(['a', 'b']);
	});
});

describe('WORD_FILTERS', () => {
	it('offers every card state by name', () => {
		expect(WORD_FILTERS.map((filter) => filter.label)).toEqual([
			'All',
			'Due now',
			'Leeches',
			'New',
			'Learning',
			'Review',
			'Relearning'
		]);
	});
});

describe('formatDue', () => {
	it('words a card by where it is in its schedule', () => {
		expect(formatDue(card({ due: NOW + 3 * DAY }), NOW)).toBe('in 3 d');
		expect(formatDue(card({ due: NOW - 2 * HOUR }), NOW)).toBe('2 h overdue');
		expect(formatDue(card({ due: NOW }), NOW)).toBe('due now');
		expect(formatDue(card({ due: undefined, entered: true }), NOW)).toBe('new');
		expect(formatDue(card({ due: undefined, entered: false }), NOW)).toBe('—');
	});
});

describe('formatRelative', () => {
	it('is "just now" within +/- 60s', () => {
		expect(formatRelative(NOW, NOW)).toBe('just now');
		expect(formatRelative(NOW + 30 * 1000, NOW)).toBe('just now');
		expect(formatRelative(NOW - 30 * 1000, NOW)).toBe('just now');
	});

	it('formats past times as "X ago"', () => {
		expect(formatRelative(NOW - 2 * HOUR, NOW)).toBe('2 h ago');
		expect(formatRelative(NOW - 3 * DAY, NOW)).toBe('3 d ago');
	});

	it('formats future times as "in X"', () => {
		expect(formatRelative(NOW + 2 * HOUR, NOW)).toBe('in 2 h');
		expect(formatRelative(NOW + 3 * DAY, NOW)).toBe('in 3 d');
	});

	it('switches units at each boundary', () => {
		expect(formatRelative(NOW + 5 * MINUTE, NOW)).toBe('in 5 min');
		expect(formatRelative(NOW + 25 * HOUR, NOW)).toBe('in 1 d');
		expect(formatRelative(NOW + 45 * DAY, NOW)).toBe('in 1 mo');
		expect(formatRelative(NOW + 400 * DAY, NOW)).toBe('in 1 yr');
	});
});

describe('formatDays', () => {
	it('shows <0.1 d for very small values', () => {
		expect(formatDays(0.05)).toBe('<0.1 d');
		expect(formatDays(0)).toBe('<0.1 d');
	});

	it('shows one decimal under a day', () => {
		expect(formatDays(0.4)).toBe('0.4 d');
	});

	it('shows a rounded integer of days under 60', () => {
		expect(formatDays(12)).toBe('12 d');
		expect(formatDays(59)).toBe('59 d');
	});

	it('shows months with one decimal between 60 and 365 days', () => {
		expect(formatDays(60)).toBe('2.0 mo');
		expect(formatDays(97)).toBe('3.2 mo');
	});

	it('shows years with one decimal at 365 days and beyond', () => {
		expect(formatDays(365)).toBe('1.0 yr');
		expect(formatDays(548)).toBe('1.5 yr');
	});
});

describe('templatesOf', () => {
	it('offers the characters card only where a word has one', () => {
		const plain = item({ cards: { read: card() } });
		const written = item({ cards: { read: card(), script: card() } });
		expect(templatesOf([plain])).toEqual(['read', 'recall', 'listen']);
		expect(templatesOf([plain, written])).toContain('script');
	});
});
