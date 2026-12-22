/**
 * Card memory as a read attached it. No FSRS here: the core computes every
 * number. "The word's card" outside Review is its `read` card.
 */

import type { CardMemory, KnowledgeItem, Template } from '$lib/types';

export const Grade = {
	Again: 1,
	Hard: 2,
	Good: 3,
	Easy: 4
} as const;

export type Grade = (typeof Grade)[keyof typeof Grade];

function cardOf(
	item: KnowledgeItem,
	template: Exclude<Template, 'write'> = 'read'
): CardMemory | undefined {
	return item.cards?.[template];
}

export function isCardDue(card: CardMemory | undefined, now: number): boolean {
	return card?.due !== undefined && card.due <= now;
}

/** The `read` card's strength bar, 0..1. Display only. */
export function strengthOf(item: KnowledgeItem): number {
	return cardOf(item)?.strength ?? 0;
}

export function reviewsOf(item: KnowledgeItem): number {
	return cardOf(item)?.reviews ?? 0;
}
