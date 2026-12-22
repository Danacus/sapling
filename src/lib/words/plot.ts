/**
 * The garden's beds: every word is one plant. A word keeps its own species for good, and what it
 * looks like today (its bed, its height, its thirst) comes from its `read` card.
 */

import { maturityOf, type Maturity } from '$lib/challenges/serve';
import type { KnowledgeItem } from '$lib/types';
import { GROWTH, type Species } from '$lib/ui/meadow';

import type { WordRow } from './view';

export interface WordPlant {
	species: Species;
	ink: 0 | 1 | 2;
	size: number;
	flip: boolean;
}

/** Back of the garden to the front, so the tall ones stand behind. */
export const BEDS: readonly { stage: Maturity; label: string; empty: string }[] = [
	{ stage: 'solid', label: 'Rooted', empty: 'Words you know well come to stand here.' },
	{ stage: 'young', label: 'Growing', empty: 'A word moves here once a review or two has held.' },
	{ stage: 'new', label: 'Sprouting', empty: 'New words come up here.' }
];

export const bedLabel = (stage: Maturity): string =>
	BEDS.find((bed) => bed.stage === stage)?.label ?? '';

const FLOWERS: readonly Species[] = ['tulip', 'daisy', 'sunflower', 'poppy', 'bell', 'bush'];
const TREES: readonly Species[] = ['round', 'leaf', 'blossom'];

/** A tree is pruned to its row, or it would hide the words behind it. */
const PRUNED = 0.74;

/** FNV-1a: ids that differ by one character land far apart. */
function hash(text: string): number {
	let value = 0x811c9dc5;
	for (let i = 0; i < text.length; i++) {
		value = Math.imul(value ^ text.charCodeAt(i), 0x01000193);
	}
	return (value ^ (value >>> 15)) >>> 0;
}

/** A grammar point grows into a tree, a word into a flower or a bush. */
export function plantOf(item: KnowledgeItem, stage: Maturity, strength: number): WordPlant {
	const seed = hash(item.id);
	const grown = item.kind === 'grammar' ? TREES : FLOWERS;
	const pruned = stage === 'solid' && grown === TREES ? PRUNED : 1;
	const species =
		stage === 'new' ? 'sprout' : stage === 'young' ? 'shoot' : grown[seed % grown.length];
	return {
		species,
		ink: ((seed >>> 8) % 3) as WordPlant['ink'],
		size: pruned * GROWTH[species] * (0.82 + 0.3 * strength),
		flip: ((seed >>> 12) & 1) === 1
	};
}

export type Beds = Record<Maturity, WordRow[]>;

/** The rows by bed, the latest planted first. */
export function bedsOf(rows: readonly WordRow[]): Beds {
	const beds: Beds = { solid: [], young: [], new: [] };
	for (const row of rows) beds[maturityOf(row.item)].push(row);
	for (const bed of Object.values(beds)) {
		bed.sort(
			(a, b) => b.item.introducedAt - a.item.introducedAt || a.item.id.localeCompare(b.item.id)
		);
	}
	return beds;
}
