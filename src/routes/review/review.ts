/**
 * The Review tab's pure bookkeeping (`docs/cards.md`): what the next card is
 * given what this session skipped or holds back, the label a grade button
 * carries, the keys a review answers to, a deck's counts line (held back by
 * a review cap or not), which of the found clips a card
 * shows and where the word sits in its line. The core decides the queue; this
 * only reads it.
 */

import type { RomanizedToken } from '$lib/romanize';
import { Grade } from '$lib/srs';
import { termKey } from '$lib/text';
import type { Clip, QueuedCard } from '$lib/types';

/** One figure of a deck's counts line, and the colour class it wears. */
export interface DeckCount {
	value: number;
	label: string;
	kind: 'due' | 'owed' | 'new';
}

/**
 * A deck's counts line. "N due · M new" as a rule; while a daily review cap
 * holds owed cards back (`owed > due`) it reads "N today · M owed" — the
 * core offers no new card then, so there is no new count to show.
 */
export function countsOf(deck: { due: number; owed: number; new: number }): DeckCount[] {
	if (deck.owed > deck.due) {
		return [
			{ value: deck.due, label: 'today', kind: 'due' },
			{ value: deck.owed, label: 'owed', kind: 'owed' }
		];
	}
	return [
		{ value: deck.due, label: 'due', kind: 'due' },
		{ value: deck.new, label: 'new', kind: 'new' }
	];
}

/** The longest a review counts for, front to grade (the core caps it too). */
export const MAX_DURATION_MS = 60_000;

export const GRADES = [
	{ grade: Grade.Again, label: 'Again', key: '1', large: true },
	{ grade: Grade.Hard, label: 'Hard', key: '2', large: false },
	{ grade: Grade.Good, label: 'Good', key: '3', large: true },
	{ grade: Grade.Easy, label: 'Easy', key: '4', large: false }
] as const;

/** The grade a key press files, or `undefined`. */
export function gradeForKey(key: string): Grade | undefined {
	return GRADES.find((g) => g.key === key)?.grade;
}

/**
 * The card to show: one put back by an undo first, else the first of the
 * queue this session has not skipped (a `listen` card whose audio cannot play
 * here).
 */
export function nextCard(
	queue: readonly QueuedCard[],
	skipped: ReadonlySet<string>,
	restored?: QueuedCard
): QueuedCard | undefined {
	return restored ?? queue.find((card) => !skipped.has(card.card));
}

/** How long until `due`, as a grade button says it: "<1m", "10m", "4h", "3d", "2mo", "1.2y". */
export function formatInterval(due: number, now: number): string {
	const ms = Math.max(0, due - now);
	const minutes = ms / 60_000;
	if (minutes < 1) return '<1m';
	if (minutes < 60) return `${Math.round(minutes)}m`;
	const hours = minutes / 60;
	if (hours < 24) return `${Math.round(hours)}h`;
	const days = hours / 24;
	if (days < 30) return `${Math.round(days)}d`;
	if (days < 365) return `${Math.round(days / 30.44)}mo`;
	return `${(days / 365.25).toFixed(1)}y`;
}

/** Front shown to grade, capped at a minute. */
export function durationOf(shownAt: number, gradedAt: number): number {
	return Math.min(MAX_DURATION_MS, Math.max(0, gradedAt - shownAt));
}

/**
 * One of `clipsFor`'s best tier, at random, so the same word is heard in
 * different places; `undefined` when nothing was found.
 */
export function pickClip(
	found: readonly Clip[],
	random: () => number = Math.random
): Clip | undefined {
	return found[Math.floor(random() * found.length)];
}

/**
 * One clip per term for the session: the first ask looks it up and picks
 * (`pickClip`), every later ask answers the same pick. So the sentence a
 * front shows is the one "Heard in" plays on the back, and again after an
 * undo; a failed lookup is no clip, and is kept as that.
 */
export function clipPicker(
	lookup: (term: string) => Promise<readonly Clip[]>,
	random: () => number = Math.random
): (term: string) => Promise<Clip | undefined> {
	const picks = new Map<string, Promise<Clip | undefined>>();
	return (term) => {
		let pick = picks.get(term);
		if (!pick) {
			pick = lookup(term).then(
				(found) => pickClip(found, random),
				() => undefined
			);
			picks.set(term, pick);
		}
		return pick;
	};
}

/**
 * A line's tokens with the word's own marked — every token that spells
 * `term` (`termKey`), the line's tokenizer having kept the term one token.
 */
export function markTerm(
	tokens: readonly RomanizedToken[],
	term: string
): { text: string; marked: boolean }[] {
	const key = termKey(term);
	return tokens.map((token) => ({ text: token.text, marked: termKey(token.text) === key }));
}
