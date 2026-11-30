/**
 * The review options form's pure half (`docs/cards.md`): the whole
 * `ReviewSettings` as the fields a learner edits, and back. The core answers
 * every template and deck filled in (`getReviewSettings`) and stores the
 * object whole, last writer wins (`setReviewSettings`), so a save writes
 * everything — what the form does not show (the `write` template, the
 * Writing deck outside Chinese) goes back exactly as it came.
 *
 * Fields are strings because they are inputs: a blank review cap is no cap,
 * and anything out of range is a message, never a silent clamp.
 */

import type { DeckSettings, ReviewOrder, ReviewSettings, TemplateSettings } from '$lib/types';

/** The word templates the form edits, in the order a word's cards show. */
export const WORD_TEMPLATES = ['read', 'recall', 'listen'] as const;
export type WordTemplate = (typeof WORD_TEMPLATES)[number];

export const TEMPLATE_LABELS: Record<WordTemplate, { name: string; what: string }> = {
	read: { name: 'Read', what: 'See the word, recall its reading and meaning.' },
	recall: { name: 'Recall', what: 'See the meaning, recall the word.' },
	listen: { name: 'Listen', what: 'Hear the word, recall what it is.' }
};

export const REVIEW_ORDERS: readonly { value: ReviewOrder; label: string; hint: string }[] = [
	{ value: 'weakest', label: 'Weakest first', hint: 'The card nearest forgetting comes first.' },
	{
		value: 'strongest',
		label: 'Most saveable first',
		hint: 'Cards you still mostly know come first: the quickest way through a backlog.'
	},
	{ value: 'due', label: 'Oldest due first', hint: 'Cards in the order they fell due.' }
];

/** Desired retention, as a percentage: what FSRS accepts. */
export const RETENTION_MIN = 70;
export const RETENTION_MAX = 99;

export interface TemplateFields {
	/** Percent, 70–99. */
	retention: string;
	/** Whether the template's rule enters cards at all. */
	on: boolean;
	/** Days of `read` stability before a card enters; unused for `read`. */
	days: string;
}

export interface ReviewForm {
	newPerDay: string;
	/** Blank: no cap. */
	reviewsPerDay: string;
	reviewOrder: ReviewOrder;
	templates: Record<WordTemplate, TemplateFields>;
	writingNewPerDay: string;
}

function percent(retention: number): string {
	return String(Math.round(retention * 100));
}

function templateFields(
	settings: TemplateSettings | undefined,
	fallbackDays: number
): TemplateFields {
	const entry = settings?.entry ?? fallbackDays;
	return {
		retention: percent(settings?.retention ?? 0.9),
		on: entry !== 'off',
		days: String(entry === 'off' ? fallbackDays : entry)
	};
}

/** The defaults a template shows when its threshold is off: the rule's own days. */
const DEFAULT_DAYS: Record<WordTemplate, number> = { read: 0, recall: 7, listen: 3 };

/** The fields for settings the core filled in. */
export function formOf(settings: ReviewSettings): ReviewForm {
	const words = settings.decks.words;
	return {
		newPerDay: String(words?.newPerDay ?? 20),
		reviewsPerDay: words?.reviewsPerDay === undefined ? '' : String(words.reviewsPerDay),
		reviewOrder: words?.reviewOrder ?? 'weakest',
		templates: {
			read: templateFields(settings.templates.read, DEFAULT_DAYS.read),
			recall: templateFields(settings.templates.recall, DEFAULT_DAYS.recall),
			listen: templateFields(settings.templates.listen, DEFAULT_DAYS.listen)
		},
		writingNewPerDay: String(settings.decks.writing?.newPerDay ?? 5)
	};
}

/** A whole number, not negative; `undefined` when it is not one. */
function count(text: string): number | undefined {
	const trimmed = text.trim();
	if (!/^\d+$/.test(trimmed)) return undefined;
	return Number(trimmed);
}

/** A number of days, not negative, fractions allowed. */
function days(text: string): number | undefined {
	const trimmed = text.trim();
	if (trimmed === '') return undefined;
	const value = Number(trimmed);
	return Number.isFinite(value) && value >= 0 ? value : undefined;
}

export type Parsed = { ok: true; settings: ReviewSettings } | { ok: false; error: string };

/**
 * The settings to save: `base` (what the core answered) with the form's
 * fields over it. `writing` is whether the Writing deck's field was shown.
 */
export function settingsOf(form: ReviewForm, base: ReviewSettings, writing: boolean): Parsed {
	const newPerDay = count(form.newPerDay);
	if (newPerDay === undefined) return { ok: false, error: 'New cards per day is a whole number.' };
	const cap = form.reviewsPerDay.trim();
	const reviewsPerDay = cap === '' ? undefined : count(cap);
	if (cap !== '' && reviewsPerDay === undefined) {
		return { ok: false, error: 'Reviews per day is a whole number, or blank for no limit.' };
	}

	const templates = { ...base.templates };
	for (const template of WORD_TEMPLATES) {
		const fields = form.templates[template];
		const name = TEMPLATE_LABELS[template].name;
		const retention = Number(fields.retention.trim());
		if (
			fields.retention.trim() === '' ||
			!Number.isFinite(retention) ||
			retention < RETENTION_MIN ||
			retention > RETENTION_MAX
		) {
			return {
				ok: false,
				error: `${name}: retention is between ${RETENTION_MIN}% and ${RETENTION_MAX}%.`
			};
		}
		let entry: TemplateSettings['entry'] = 'off';
		if (fields.on) {
			const threshold = template === 'read' ? 0 : days(fields.days);
			if (threshold === undefined) {
				return { ok: false, error: `${name}: the threshold is a number of days.` };
			}
			entry = threshold;
		}
		templates[template] = { entry, retention: retention / 100 };
	}

	const words: DeckSettings = { ...base.decks.words, newPerDay, reviewOrder: form.reviewOrder };
	if (reviewsPerDay === undefined) delete words.reviewsPerDay;
	else words.reviewsPerDay = reviewsPerDay;
	const decks = { ...base.decks, words };
	if (writing) {
		const writingNew = count(form.writingNewPerDay);
		if (writingNew === undefined) {
			return { ok: false, error: 'New characters per day is a whole number.' };
		}
		decks.writing = { ...base.decks.writing, newPerDay: writingNew };
	}
	return { ok: true, settings: { templates, decks } };
}
