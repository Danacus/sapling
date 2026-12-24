/**
 * The word ledger's filtering and sorting, done here so typing in the search box is instant.
 */

import { isCardDue } from '$lib/srs';
import type { CardMemory, CardState, KnowledgeItem, Template } from '$lib/types';

export type WordTemplate = Exclude<Template, 'build' | 'write'>;

const WORD_TEMPLATES: readonly WordTemplate[] = ['read', 'script', 'recall', 'listen'];

/** The cards to offer for these words: `script` only where a word has a reading to hide. */
export function templatesOf(items: readonly KnowledgeItem[]): readonly WordTemplate[] {
	return WORD_TEMPLATES.filter((t) => t !== 'script' || items.some((item) => item.cards?.script));
}

export const TEMPLATE_LABELS: Record<WordTemplate, string> = {
	read: 'Read',
	script: 'Characters',
	recall: 'Recall',
	listen: 'Listen'
};

export const STATE_LABELS: Record<CardState, string> = {
	new: 'New',
	learning: 'Learning',
	review: 'Review',
	relearning: 'Relearning'
};

/** What a card that does not exist yet reads as. */
const NO_CARD: CardMemory = {
	state: 'new',
	retrievability: 0,
	stability: 0,
	strength: 0,
	reviews: 0,
	lapses: 0,
	status: 'auto',
	entered: false,
	leech: false
};

export interface WordRow {
	item: KnowledgeItem;
	card: CardMemory;
	due: boolean;
}

export function toWordRow(
	item: KnowledgeItem,
	now: number,
	template: WordTemplate = 'read'
): WordRow {
	const card = item.cards?.[template] ?? NO_CARD;
	return { item, card, due: isCardDue(card, now) };
}

// Filtering ------------------------------------------------------------------

export type WordFilter = 'all' | 'due' | 'leech' | CardState;

export const WORD_FILTERS: readonly { value: WordFilter; label: string }[] = [
	{ value: 'all', label: 'All' },
	{ value: 'due', label: 'Due now' },
	{ value: 'leech', label: 'Leeches' },
	...(['new', 'learning', 'review', 'relearning'] as const).map((value) => ({
		value,
		label: STATE_LABELS[value]
	}))
];

/** The filters the garden can show: its beds stand in for the card states. */
export const PLOT_FILTERS: typeof WORD_FILTERS = [
	{ value: 'all', label: 'All' },
	{ value: 'due', label: 'Thirsty' },
	{ value: 'leech', label: 'Leeches' }
];

export function matchesFilter(row: WordRow, filter: WordFilter): boolean {
	if (filter === 'all') return true;
	if (filter === 'due') return row.due;
	if (filter === 'leech') return row.card.leech;
	return row.card.state === filter;
}

function matchesSearch({ item }: WordRow, needle: string): boolean {
	return `${item.term} ${item.meaning} ${item.romanization ?? ''}`.toLowerCase().includes(needle);
}

// Sorting --------------------------------------------------------------------

interface Sort {
	label: string;
	value?: (row: WordRow) => number | undefined;
	/** The row's readout. Without one the row draws its strength bar. */
	text?: (row: WordRow, now: number) => string;
}

export const SORTS = {
	due: {
		label: 'Due date',
		value: ({ card }) => card.due,
		text: ({ card }, now) => formatDue(card, now)
	},
	strength: { label: 'Strength', value: ({ card }) => card.strength },
	retrievability: {
		label: 'Recall chance',
		value: ({ card }) => card.retrievability,
		text: ({ card }) => formatPercent(card.retrievability)
	},
	stability: {
		label: 'Stability',
		value: ({ card }) => card.stability,
		text: ({ card }) => formatDays(card.stability)
	},
	reviews: {
		label: 'Reviews',
		value: ({ card }) => card.reviews,
		text: ({ card }) => `${card.reviews}`
	},
	lapses: {
		label: 'Lapses',
		value: ({ card }) => card.lapses,
		text: ({ card }) => `${card.lapses}`
	},
	introduced: {
		label: 'First seen',
		value: ({ item }) => item.introducedAt,
		text: ({ item }, now) => formatRelative(item.introducedAt, now)
	},
	alpha: { label: 'Alphabetical' }
} satisfies Record<string, Sort>;

export type SortKey = keyof typeof SORTS;
type SortDir = 'asc' | 'desc';

export interface WordQuery {
	search: string;
	sort: SortKey;
	dir: SortDir;
	filter: WordFilter;
}

/** Ties break by term, then id, so equal rows never swap between renders. */
function compareRows({ sort, dir }: WordQuery): (a: WordRow, b: WordRow) => number {
	const sign = dir === 'asc' ? 1 : -1;
	const { value }: Sort = SORTS[sort];
	const byTerm = (a: WordRow, b: WordRow) => a.item.term.localeCompare(b.item.term);
	return (a, b) => {
		if (value) {
			const av = value(a);
			const bv = value(b);
			if (av === undefined || bv === undefined) {
				if (av !== bv) return av === undefined ? 1 : -1;
			} else if (av !== bv) return (av - bv) * sign;
		}
		return byTerm(a, b) * (value ? 1 : sign) || a.item.id.localeCompare(b.item.id);
	};
}

export function filterWords(rows: readonly WordRow[], query: WordQuery): WordRow[] {
	const needle = query.search.trim().toLowerCase();
	return rows
		.filter((row) => matchesFilter(row, query.filter) && matchesSearch(row, needle))
		.sort(compareRows(query));
}

// Wording --------------------------------------------------------------------

const MINUTE = 60 * 1000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;
const MONTH = 30.44 * DAY;
const YEAR = 365.25 * DAY;

/** Smallest first; a span is worded in the last unit that fits it. */
const UNITS = [
	[MINUTE, 'min'],
	[HOUR, 'h'],
	[DAY, 'd'],
	[MONTH, 'mo'],
	[YEAR, 'yr']
] as const;

/** 'just now', '2 h ago', 'in 3 d', 'in 4 mo'. */
export function formatRelative(ts: number, now: number): string {
	const span = Math.abs(ts - now);
	const unit = UNITS.findLast(([ms]) => span >= ms);
	if (!unit) return 'just now';
	const text = `${Math.round(span / unit[0])} ${unit[1]}`;
	return ts < now ? `${text} ago` : `in ${text}`;
}

/** 'in 3 d' ahead of time, '2 h overdue' behind it, 'new' before a first review. */
export function formatDue(card: CardMemory, now: number): string {
	if (card.due === undefined) return card.entered ? 'new' : '—';
	const relative = formatRelative(card.due, now);
	if (card.due > now) return relative;
	return relative === 'just now' ? 'due now' : relative.replace(/ ago$/, ' overdue');
}

/** '<0.1 d', '0.4 d', '12 d', '3.2 mo', '1.5 yr'. */
export function formatDays(days: number): string {
	if (days < 0.1) return '<0.1 d';
	if (days < 1) return `${days.toFixed(1)} d`;
	if (days < 60) return `${Math.round(days)} d`;
	if (days < 365) return `${(days / 30.44).toFixed(1)} mo`;
	return `${(days / 365.25).toFixed(1)} yr`;
}

export function formatPercent(fraction: number): string {
	return `${Math.round(fraction * 100)}%`;
}

export function formatDate(ts: number): string {
	return new Date(ts).toLocaleDateString(undefined, {
		day: 'numeric',
		month: 'short',
		year: 'numeric'
	});
}

/** Red under about 5 days of stability, amber under about 18, green above. */
export function strengthColor(strength: number): string {
	if (strength < 0.5) return 'var(--danger)';
	if (strength < 0.85) return 'var(--amber)';
	return 'var(--primary)';
}
