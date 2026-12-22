import type { Challenges } from '$lib/db/generated/challenges';
import type { Maturity } from '$lib/db/generated/index';
import { challenges } from '$lib/db/wasm/sapling_core';
import { strengthOf } from '$lib/srs';
import type { KnowledgeItem } from '$lib/types';

export type { Maturity };

/** Which readings a served challenge shows, with per-word overrides by term. */
export interface ReadingPlan {
	sentence: boolean;
	byTerm: ReadonlyMap<string, boolean>;
}

function ask<M extends keyof Challenges>(method: M, strength: number): ReturnType<Challenges[M]> {
	return JSON.parse(challenges(method, JSON.stringify([{ strength }]))) as ReturnType<
		Challenges[M]
	>;
}

export function maturityOf(item: KnowledgeItem): Maturity {
	return ask('maturityOf', strengthOf(item));
}

/** The chance the reader hides a word's reading at this strength, under `'adaptive'`. */
export function hideReadingProbability(strength: number): number {
	return ask('hideReadingProbability', strength);
}
