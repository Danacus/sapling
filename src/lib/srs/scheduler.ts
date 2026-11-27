/**
 * Card memory, as the frontend sees it (`docs/cards.md`).
 *
 * **There is no FSRS here.** The one implementation lives in
 * `crates/sapling-srs`, which the core runs beside SQLite: it folds each
 * card's reviews into its state and derives what a screen reads — `due`,
 * `retrievability`, `stability`, `strength` — attaching every word's cards to
 * it as {@link KnowledgeItem.cards}. Only the Review tab and the writing screen
 * grade a card (`reviewCard`, `recordWriting`); everything else reads. "The
 * word's card" anywhere outside Review is its `read` card.
 *
 * Every function is pure. Where a comparison needs the clock, callers pass
 * `now` explicitly — {@link isDue} is a date comparison and nothing more, over
 * numbers computed when the row was fetched.
 */

import type { CardMemory, KnowledgeItem, Template } from '$lib/types';

/** The grades a review is filed under, Again to Easy. */
export const Grade = {
	Again: 1,
	Hard: 2,
	Good: 3,
	Easy: 4
} as const;

export type Grade = (typeof Grade)[keyof typeof Grade];

/** One of a word's cards, or `undefined` for a word with none. */
export function cardOf(
	item: KnowledgeItem,
	template: Exclude<Template, 'write'> = 'read'
): CardMemory | undefined {
	return item.cards?.[template];
}

/** When the `read` card is next owed; a card never reviewed is owed `now`. */
export function dueAt(item: KnowledgeItem, now: number): number {
	return cardOf(item)?.due ?? now;
}

/** True when the card is due at (or before) `now`. */
export function isCardDue(card: CardMemory | undefined, now: number): boolean {
	return card?.due !== undefined && card.due <= now;
}

/** True when the word's `read` card has a review and is due at `now`. */
export function isDue(item: KnowledgeItem, now: number): boolean {
	return isCardDue(cardOf(item), now);
}

/** The `read` card's strength bar, 0..1. Display only. */
export function strengthOf(item: KnowledgeItem): number {
	return cardOf(item)?.strength ?? 0;
}

/** The `read` card's probability of recall, as of the read. Zero before its first review. */
export function retrievabilityOf(item: KnowledgeItem): number {
	return cardOf(item)?.retrievability ?? 0;
}

/** Reviews of the `read` card so far. */
export function reviewsOf(item: KnowledgeItem): number {
	return cardOf(item)?.reviews ?? 0;
}

/**
 * A short list of the words most worth putting in front of the learner: the
 * `read` cards owed now, most overdue first, topped up with the soonest owed.
 * The reading composer's focus words; capped at `maxItems` (default 12).
 */
export function selectSessionItems(
	items: KnowledgeItem[],
	opts: { now: number; maxItems?: number }
): { reviewItems: KnowledgeItem[] } {
	const maxItems = opts.maxItems ?? 12;
	const byDue = (a: KnowledgeItem, b: KnowledgeItem) => dueAt(a, opts.now) - dueAt(b, opts.now);
	const dueNow = (item: KnowledgeItem) => isDue(item, opts.now);
	const owed = items.filter(dueNow).sort(byDue);
	const ahead = items.filter((item) => !dueNow(item)).sort(byDue);
	return { reviewItems: [...owed, ...ahead].slice(0, maxItems) };
}
