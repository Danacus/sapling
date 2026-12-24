/**
 * The review settings as editable fields, and back. Out of range is a message, never a silent
 * clamp.
 */
import type { DeckSettings, ReviewOrder, ReviewSettings, TemplateSettings } from '$lib/types';

export const WORD_TEMPLATES = ['read', 'script', 'recall', 'listen'] as const;
export type WordTemplate = (typeof WORD_TEMPLATES)[number];

export const TEMPLATE_LABELS: Record<WordTemplate, { name: string; what: string }> = {
	read: { name: 'Read', what: 'See the word, with its reading if it has one, recall its meaning.' },
	script: {
		name: 'Characters',
		what: 'See the word without its reading, recall its reading and meaning.'
	},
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

export const RETENTION_MIN = 70;
export const RETENTION_MAX = 99;

export interface TemplateFields {
	retention: string;
	on: boolean;
	/** Days of `read` stability before a card enters. Unused for `read`. */
	days: string;
}

export interface ReviewForm {
	newPerDay: string;
	reviewsPerDay: string;
	reviewOrder: ReviewOrder;
	templates: Record<WordTemplate, TemplateFields>;
	writingNewPerDay: string;
	strokes: boolean;
}

function templateFields(
	settings: TemplateSettings | undefined,
	fallbackDays: number
): TemplateFields {
	const entry = settings?.entry ?? fallbackDays;
	return {
		retention: String(Math.round((settings?.retention ?? 0.9) * 100)),
		on: entry !== 'off',
		days: String(entry === 'off' ? fallbackDays : entry)
	};
}

const DEFAULT_DAYS: Record<WordTemplate, number> = { read: 0, script: 7, recall: 7, listen: 3 };

export function formOf(settings: ReviewSettings): ReviewForm {
	const words = settings.decks.words;
	return {
		newPerDay: String(words?.newPerDay ?? 20),
		reviewsPerDay: words?.reviewsPerDay === undefined ? '' : String(words.reviewsPerDay),
		reviewOrder: words?.reviewOrder ?? 'weakest',
		templates: {
			read: templateFields(settings.templates.read, DEFAULT_DAYS.read),
			script: templateFields(settings.templates.script, DEFAULT_DAYS.script),
			recall: templateFields(settings.templates.recall, DEFAULT_DAYS.recall),
			listen: templateFields(settings.templates.listen, DEFAULT_DAYS.listen)
		},
		writingNewPerDay: String(settings.decks.writing?.newPerDay ?? 5),
		strokes: settings.decks.writing?.strokes ?? false
	};
}

function count(text: string, what: string): number {
	if (!/^\d+$/.test(text.trim())) throw new Error(`${what} is a whole number.`);
	return Number(text);
}

function templateOf(template: WordTemplate, fields: TemplateFields): TemplateSettings {
	const { name } = TEMPLATE_LABELS[template];
	const retention = Number(fields.retention);
	if (!(retention >= RETENTION_MIN && retention <= RETENTION_MAX)) {
		throw new Error(`${name}: retention is between ${RETENTION_MIN}% and ${RETENTION_MAX}%.`);
	}
	if (!fields.on) return { entry: 'off', retention: retention / 100 };
	const days = template === 'read' ? 0 : Number(fields.days.trim() || NaN);
	if (!(Number.isFinite(days) && days >= 0)) {
		throw new Error(`${name}: the threshold is a number of days.`);
	}
	return { entry: days, retention: retention / 100 };
}

/**
 * `base` with the form over it, since settings are stored whole. Throws the message for the
 * first bad field.
 */
export function settingsOf(
	form: ReviewForm,
	base: ReviewSettings,
	writing: boolean
): ReviewSettings {
	const words: DeckSettings = {
		...base.decks.words,
		newPerDay: count(form.newPerDay, 'New cards per day'),
		reviewOrder: form.reviewOrder
	};
	delete words.reviewsPerDay;
	if (form.reviewsPerDay.trim()) {
		words.reviewsPerDay = count(form.reviewsPerDay, 'A limit on reviews per day');
	}
	const decks = { ...base.decks, words };
	if (writing) {
		const newPerDay = count(form.writingNewPerDay, 'New characters per day');
		decks.writing = { ...base.decks.writing, newPerDay, strokes: form.strokes };
	}
	const templates = { ...base.templates };
	for (const template of WORD_TEMPLATES) {
		templates[template] = templateOf(template, form.templates[template]);
	}
	return { templates, decks };
}
