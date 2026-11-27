/**
 * Card memory as a read returns it, for tests: the core derives these numbers
 * and nothing in the app computes one, so a test states them.
 */
import type { CardMemory, KnowledgeItem } from '$lib/types';

/** A card reviewed once, due at `due`, unless `overrides` say otherwise. */
export function card(overrides: Partial<CardMemory> = {}): CardMemory {
	return {
		state: 'review',
		due: 0,
		retrievability: 1,
		stability: 1,
		strength: 0.5,
		reviews: 1,
		lapses: 0,
		status: 'auto',
		entered: true,
		leech: false,
		...overrides
	};
}

/** `item` with its `read` card standing at `overrides`. */
export function withRead(item: KnowledgeItem, overrides: Partial<CardMemory> = {}): KnowledgeItem {
	return { ...item, cards: { ...item.cards, read: card(overrides) } };
}
