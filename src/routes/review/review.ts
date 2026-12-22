import type { RomanizedToken } from '$lib/romanize';
import { Grade } from '$lib/srs';
import { termKey } from '$lib/text';
import type { Clip, DeckSummary, Face, QueuedCard } from '$lib/types';

export type DeckCounts = Pick<DeckSummary, 'due' | 'owed' | 'new'>;

/** A deck's counts line. No new card is offered while the daily limit holds reviews back. */
export function countsOf(deck: DeckCounts) {
	return deck.owed > deck.due
		? ([
				{ value: deck.due, label: 'today', kind: 'due' },
				{ value: deck.owed, label: 'owed', kind: 'owed' }
			] as const)
		: ([
				{ value: deck.due, label: 'due', kind: 'due' },
				{ value: deck.new, label: 'new', kind: 'new' }
			] as const);
}

/** In key order: 1 to 4. */
export const GRADES = [
	{ grade: Grade.Again, label: 'Again' },
	{ grade: Grade.Hard, label: 'Hard' },
	{ grade: Grade.Good, label: 'Good' },
	{ grade: Grade.Easy, label: 'Easy' }
] as const;

export function gradeForKey(key: string): Grade | undefined {
	return GRADES.find(({ grade }) => key === String(grade))?.grade;
}

export function shows(card: QueuedCard, face: Face, revealed: boolean): boolean {
	return card.front.includes(face) || (revealed && card.back.includes(face));
}

/** How long until `due`, as a grade button says it: "<1m", "10m", "4h", "3d", "2mo", "1.2y". */
export function formatInterval(due: number, now: number): string {
	const minutes = Math.max(0, due - now) / 60_000;
	if (minutes < 1) return '<1m';
	if (minutes < 60) return `${Math.round(minutes)}m`;
	const hours = minutes / 60;
	if (hours < 24) return `${Math.round(hours)}h`;
	const days = hours / 24;
	if (days < 30) return `${Math.round(days)}d`;
	if (days < 365) return `${Math.round(days / 30.44)}mo`;
	return `${(days / 365.25).toFixed(1)}y`;
}

/**
 * One random clip per term for the session, so a front's sentence is the one heard on its back.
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
				(found) => found[Math.floor(random() * found.length)],
				() => undefined
			);
			picks.set(term, pick);
		}
		return pick;
	};
}

export function markTerm(
	tokens: readonly RomanizedToken[],
	term: string
): { text: string; marked: boolean }[] {
	const key = termKey(term);
	return tokens.map((token) => ({ text: token.text, marked: termKey(token.text) === key }));
}
