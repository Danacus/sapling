/**
 * The seam every player sits behind. Milliseconds everywhere: seconds stay inside the
 * implementations.
 */

export interface Player {
	currentTime(): number;
	/** Jumps to `ms`; does not start or stop playback by itself. */
	seek(ms: number): void;
	play(): void;
	pause(): void;
	paused(): boolean;
	/**
	 * Calls `cb` whenever the position moves, a seek or a pause included. Returns the
	 * unsubscribe.
	 */
	onTime(cb: (ms: number) => void): () => void;
	destroy(): void;
}

/**
 * A player that never plays, so a host that cannot reach YouTube fails through `onFail` like
 * any other.
 */
export function deadPlayer(): Player {
	const listeners = new Set<(ms: number) => void>();
	return {
		currentTime: () => 0,
		seek: () => {},
		play: () => {},
		pause: () => {},
		paused: () => true,
		onTime(cb) {
			listeners.add(cb);
			cb(0);
			return () => listeners.delete(cb);
		},
		destroy() {
			listeners.clear();
		}
	};
}
