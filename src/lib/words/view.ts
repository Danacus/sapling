/**
 * Derived, read-only view of the knowledge base for the words/vocabulary
 * ledger page (`src/routes/words`). Everything here is pure and takes `now`
 * explicitly — the same discipline as `$lib/srs` — so the page can compute a
 * fresh view on every render without smuggling a clock into the model.
 *
 * A row is one word seen through one of its cards (`docs/cards.md`): filters
 * and sorts work per template, `read` by default. Every number comes off the
 * card memory the core attached when the row was read.
 */

import type { CardMemory, CardState, KnowledgeItem, Template } from '$lib/types';
import { isCardDue } from '$lib/srs';

export type WordTemplate = Exclude<Template, 'write'>;

/** The word templates, in the order the ledger shows them side by side. */
export const WORD_TEMPLATES: readonly WordTemplate[] = ['read', 'recall', 'listen'];

/** What a card that does not exist yet reads as: new, unreviewed. */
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

/** One word through one of its cards, derived once per render. */
export interface WordRow {
	item: KnowledgeItem;
	template: WordTemplate;
	card: CardMemory;
	due: boolean;
}

export function toWordRow(
	item: KnowledgeItem,
	now: number,
	template: WordTemplate = 'read'
): WordRow {
	const card = item.cards?.[template] ?? NO_CARD;
	return { item, template, card, due: isCardDue(card, now) };
}

export type SortKey =
	| 'strength'
	| 'due'
	| 'stability'
	| 'retrievability'
	| 'lapses'
	| 'reviews'
	| 'introduced'
	| 'alpha';

export type SortDir = 'asc' | 'desc';

export type StateFilter = 'all' | 'due' | 'leech' | 'suspended' | CardState;

export interface WordQuery {
	search: string;
	sort: SortKey;
	dir: SortDir;
	filter: StateFilter;
}

/** The metric a sort key pulls out of a row; `null` for a card never due. */
function sortValue(row: WordRow, key: SortKey): number | null {
	switch (key) {
		case 'strength':
			return row.card.strength;
		case 'due':
			return row.card.due ?? null;
		case 'stability':
			return row.card.stability;
		case 'retrievability':
			return row.card.retrievability;
		case 'lapses':
			return row.card.lapses;
		case 'reviews':
			return row.card.reviews;
		case 'introduced':
			return row.item.introducedAt;
		case 'alpha':
			return null;
	}
}

/**
 * The total-order comparator for one query: primary key per `sort` (nulls
 * always last, regardless of `dir`), then term, then id, so ties never
 * reorder between renders.
 */
function compareRows(query: WordQuery): (a: WordRow, b: WordRow) => number {
	const sign = query.dir === 'asc' ? 1 : -1;
	return (a, b) => {
		if (query.sort === 'alpha') {
			const byTerm = a.item.term.localeCompare(b.item.term) * sign;
			if (byTerm !== 0) return byTerm;
		} else {
			const av = sortValue(a, query.sort);
			const bv = sortValue(b, query.sort);
			if (av === null && bv === null) {
				// fall through to the tie-break below
			} else if (av === null) {
				return 1;
			} else if (bv === null) {
				return -1;
			} else if (av !== bv) {
				return (av - bv) * sign;
			}
		}
		const byTerm = a.item.term.localeCompare(b.item.term);
		if (byTerm !== 0) return byTerm;
		return a.item.id.localeCompare(b.item.id);
	};
}

function matchesFilter(row: WordRow, filter: StateFilter): boolean {
	switch (filter) {
		case 'all':
			return true;
		case 'due':
			return row.due;
		case 'leech':
			return row.card.leech;
		case 'suspended':
			return row.card.status === 'suspended';
		default:
			return row.card.state === filter;
	}
}

function matchesSearch(row: WordRow, needle: string): boolean {
	if (needle === '') return true;
	const haystack =
		`${row.item.term} ${row.item.meaning} ${row.item.romanization ?? ''}`.toLowerCase();
	return haystack.includes(needle);
}

/** Filter + search + sort over rows that have already been derived. */
export function filterWords(rows: WordRow[], query: WordQuery): WordRow[] {
	const needle = query.search.trim().toLowerCase();
	return rows
		.filter((row) => matchesFilter(row, query.filter))
		.filter((row) => matchesSearch(row, needle))
		.sort(compareRows(query));
}

/** Derive + filter + search + sort, for callers that have no rows in hand. */
export function queryWords(
	items: KnowledgeItem[],
	query: WordQuery,
	now: number,
	template: WordTemplate = 'read'
): WordRow[] {
	return filterWords(
		items.map((item) => toWordRow(item, now, template)),
		query
	);
}

/** UI names for the four card states. */
export const STATE_LABELS: Record<CardState, string> = {
	new: 'New',
	learning: 'Learning',
	review: 'Review',
	relearning: 'Relearning'
};

/** UI names for the word templates. */
export const TEMPLATE_LABELS: Record<WordTemplate, string> = {
	read: 'Read',
	recall: 'Recall',
	listen: 'Listen'
};

const MINUTE = 60 * 1000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;
const MONTH = 30.44 * DAY;
const YEAR = 365.25 * DAY;

/** Coarse relative time for due/last-review cells: 'just now', '2 h ago', 'in 3 d', 'in 4 mo', ... */
export function formatRelative(ts: number, now: number): string {
	const delta = ts - now;
	const abs = Math.abs(delta);

	if (abs < MINUTE) return 'just now';

	let value: number;
	let unit: string;
	if (abs < HOUR) {
		value = Math.round(abs / MINUTE);
		unit = 'min';
	} else if (abs < DAY) {
		value = Math.round(abs / HOUR);
		unit = 'h';
	} else if (abs < MONTH) {
		value = Math.round(abs / DAY);
		unit = 'd';
	} else if (abs < YEAR) {
		value = Math.round(abs / MONTH);
		unit = 'mo';
	} else {
		value = Math.round(abs / YEAR);
		unit = 'yr';
	}

	const text = `${value} ${unit}`;
	return delta < 0 ? `${text} ago` : `in ${text}`;
}

/** Days with one sensible unit for stability: '<0.1 d', '0.4 d', '12 d', '3.2 mo', '1.5 yr'. */
export function formatDays(days: number): string {
	if (days < 0.1) return '<0.1 d';
	if (days < 1) return `${days.toFixed(1)} d`;
	if (days < 60) return `${Math.round(days)} d`;
	if (days < 365) return `${(days / 30.44).toFixed(1)} mo`;
	return `${(days / 365.25).toFixed(1)} yr`;
}
