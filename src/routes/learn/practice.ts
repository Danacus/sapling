/**
 * Why practice cannot start, read off the words the stream saw when it
 * stopped before its first answer. The page shows it in place of the stream.
 */

import { reviewsOf } from '$lib/srs';
import type { KnowledgeItem } from '$lib/types';

export interface Unavailable {
	body: string;
	/** Where the learner can go to fix it. */
	actions: { href: string; label: string }[];
	/** Whether trying again could help: the store or the connection may move. */
	retry: boolean;
}

/** `reason` is the stream's own; `writable` whether a batch could be written now. */
export function unavailableFor(
	items: readonly KnowledgeItem[],
	reason: string,
	writable: boolean
): Unavailable {
	if (items.length === 0) {
		return {
			body: 'No words yet — a lesson practises words you already have.',
			actions: [
				{ href: '/converse', label: 'Have a conversation' },
				{ href: '/chat', label: 'Ask the assistant' }
			],
			retry: false
		};
	}
	if (!items.some((item) => reviewsOf(item) > 0)) {
		return {
			body: 'Practice uses the words you have learnt in Review. Learn a few there first.',
			actions: [{ href: '/review', label: 'Go to Review' }],
			retry: false
		};
	}
	if (!writable) {
		return {
			body: "Nothing to practise yet, and you're offline — new challenges are written once you're back.",
			actions: [],
			retry: true
		};
	}
	return { body: reason, actions: [], retry: true };
}
