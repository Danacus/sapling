/**
 * What grows in the `Meadow`, from the counts alone. A plant's place depends only on its own
 * index, so a new word adds one plant and never moves another.
 */

import type { Garden } from '$lib/types';

export type Species =
	| 'sprout'
	| 'shoot'
	| 'tulip'
	| 'daisy'
	| 'sunflower'
	| 'poppy'
	| 'bell'
	| 'leaf'
	| 'round'
	| 'blossom'
	| 'bush';
export type Row = 0 | 1 | 2;

export interface Plant {
	id: string;
	species: Species;
	/** Back to front. */
	row: Row;
	/** 0 to 1 along the row. */
	x: number;
	size: number;
	/** A tree, which keeps out from under words laid over the sky. */
	tall: boolean;
	flip: boolean;
	/** Which of the species' inks. */
	ink: 0 | 1 | 2;
}

type Stage = 'new' | 'young' | 'solid';

const MOST: Record<Stage, number> = { new: 8, young: 10, solid: 34 };

/** Small plants are drawn small in their box; this brings them up to be seen. */
export const GROWTH: Record<Species, number> = {
	sprout: 1.7,
	shoot: 1.35,
	tulip: 1.35,
	daisy: 1.3,
	sunflower: 1.3,
	poppy: 1.3,
	bell: 1.3,
	leaf: 1.5,
	round: 1.55,
	blossom: 1.45,
	bush: 1.15
};

const TALL: readonly Species[] = ['leaf', 'round', 'blossom'];

/** Every word shows at first; later the plot fills ever more slowly, until it is full. */
export function plantsFor(count: number, most: number): number {
	const shown = count <= 12 ? count : 12 + Math.floor((count - 12) ** 0.7);
	return Math.min(most, shown);
}

const SETTLED: { species: Species; row: Row }[] = [
	{ species: 'leaf', row: 1 },
	{ species: 'tulip', row: 2 },
	{ species: 'blossom', row: 0 },
	{ species: 'daisy', row: 2 },
	{ species: 'round', row: 0 },
	{ species: 'leaf', row: 0 },
	{ species: 'bush', row: 1 },
	{ species: 'tulip', row: 2 },
	{ species: 'round', row: 1 },
	{ species: 'leaf', row: 0 },
	{ species: 'daisy', row: 2 },
	{ species: 'blossom', row: 1 },
	{ species: 'bush', row: 0 }
];

/** Successive steps of the golden ratio spread points evenly however many there are. */
const spread = (index: number, offset: number) => (offset + index * 0.618034) % 1;

const OFFSETS: Record<Stage, number> = { new: 0.13, young: 0.47, solid: 0.71 };

function plant(stage: Stage, index: number): Plant {
	const settled = SETTLED[index % SETTLED.length];
	const species = stage === 'new' ? 'sprout' : stage === 'young' ? 'shoot' : settled.species;
	const roll = spread(index, OFFSETS[stage] / 2);
	return {
		id: `${stage}-${index}`,
		species,
		tall: TALL.includes(species),
		row: stage === 'solid' ? settled.row : stage === 'young' && index % 2 ? 1 : 2,
		x: spread(index, OFFSETS[stage]),
		size: GROWTH[species] * (0.82 + 0.36 * roll),
		flip: index % 2 === 1,
		ink: (index % 3) as Plant['ink']
	};
}

export function plantsOf(garden: Pick<Garden, Stage>): Plant[] {
	return (['solid', 'young', 'new'] as const).flatMap((stage) =>
		Array.from({ length: plantsFor(garden[stage], MOST[stage]) }, (_, index) => plant(stage, index))
	);
}

const RIDGES = [
	{ base: 0.6, swell: 0.1, waves: 1.1, phase: 0.6 },
	{ base: 0.4, swell: 0.07, waves: 1.6, phase: 3.4 },
	{ base: 0.18, swell: 0.05, waves: 1.3, phase: 1.2 }
];

/** How high the ground of a row lies at `x`, as a share of the scene. */
export function groundAt(row: Row, x: number): number {
	const { base, swell, waves, phase } = RIDGES[row];
	return base + swell * Math.sin(phase + x * waves * 2 * Math.PI);
}

/** The row's hill in a 100 by 100 box, down from its ridge. */
export function hillPath(row: Row): string {
	const ridge = Array.from({ length: 41 }, (_, step) => {
		const x = step / 40;
		return `${(x * 100).toFixed(1)} ${(100 - groundAt(row, x) * 100).toFixed(2)}`;
	});
	return `M0 100L${ridge.join('L')}L100 100Z`;
}
