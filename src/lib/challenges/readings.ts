/**
 * The served reading plan applied to what a component renders: a tracked word follows its own
 * roll, everything else the whole challenge's.
 */

import type { RomanizedToken } from '$lib/romanize';
import type { ReadingPlan } from './serve';

export function applyPlan(tokens: RomanizedToken[], plan: ReadingPlan): RomanizedToken[] {
	return tokens.map((token) =>
		(plan.byTerm.get(token.text) ?? plan.sentence) ? token : { text: token.text, reading: null }
	);
}

/**
 * Ruby tokens for a target-language slot, with the plan applied — or `null`
 * for a language with no local romanizer, where the stored reading is used.
 */
export function rubyFor(
	tokenize: ((text: string) => RomanizedToken[]) | null,
	readings: ReadingPlan
): (text: string) => RomanizedToken[] | null {
	if (!tokenize) return () => null;
	return (text) => applyPlan(tokenize(text), readings);
}

/**
 * A sentence-wide stored reading, gated by the whole-challenge roll. `''` when hidden or
 * absent.
 */
export function storedReading(readings: ReadingPlan, stored: string | undefined | null): string {
	return (readings.sentence ? stored : '') ?? '';
}

function termReading(
	readings: ReadingPlan,
	term: string,
	stored: string | undefined | null
): string {
	return (readings.byTerm.get(term) ?? readings.sentence) ? (stored ?? '') : '';
}

export function readingSlot(
	tokenize: ((text: string) => RomanizedToken[]) | null,
	readings: ReadingPlan,
	text: string,
	stored: string | undefined | null
): { tokens: RomanizedToken[] | null; reading: string } {
	return {
		tokens: tokenize ? applyPlan(tokenize(text), readings) : null,
		reading: termReading(readings, text, stored)
	};
}
