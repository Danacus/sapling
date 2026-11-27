/**
 * How each rung of the writing ladder draws. The core decides the level and
 * grades the outcome (`crates/sapling-db/src/writing.rs`); this only says what
 * hanzi-writer shows at it.
 */

export interface LevelSetup {
	name: string;
	/** Play the stroke order once before the quiz. */
	demo: boolean;
	outline: boolean;
	/** Misses on one stroke before it is highlighted, or `false` for never. */
	hintAfter: number | false;
}

export const LEVELS: readonly LevelSetup[] = [
	{ name: 'Watch, then trace', demo: true, outline: true, hintAfter: 1 },
	{ name: 'Trace', demo: false, outline: true, hintAfter: 3 },
	{ name: 'Write, with hints', demo: false, outline: false, hintAfter: 3 },
	{ name: 'Write from memory', demo: false, outline: false, hintAfter: false }
];

/** The setup for `level`, clamped onto the ladder. */
export function levelSetup(level: number): LevelSetup {
	return LEVELS[Math.min(Math.max(Math.trunc(level), 0), LEVELS.length - 1)];
}
