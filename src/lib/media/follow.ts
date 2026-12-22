/**
 * Which line is being spoken at a position in milliseconds. Segments with no timings are
 * skipped, never landed on.
 */

export interface Timed {
	start?: number;
	end?: number;
}

/** Whether a segment carries a usable span. Both or neither, per the importer. */
function timed(segment: Timed | undefined): segment is { start: number; end: number } {
	return (
		segment !== undefined && typeof segment.start === 'number' && typeof segment.end === 'number'
	);
}

/**
 * The last segment whose `[start, end)` contains `ms`, else the last to have started, else
 * `-1`.
 */
export function segmentAt(segments: readonly Timed[], ms: number): number {
	let started = -1;
	let running = -1;
	for (let i = 0; i < segments.length; i += 1) {
		const segment = segments[i];
		if (!timed(segment)) continue;
		if (segment.start > ms) break;
		started = i;
		if (ms < segment.end) running = i;
	}
	return running >= 0 ? running : started;
}

/**
 * When segment `i` is done: its end, or the next one's start if sooner, since captions linger
 * into the next line.
 */
export function pauseAt(segments: readonly Timed[], i: number): number | undefined {
	const segment = segments[i];
	if (!timed(segment)) return undefined;
	const next = segments[nextTimed(segments, i)];
	return timed(next) && next.start > segment.start
		? Math.min(segment.end, next.start)
		: segment.end;
}

/**
 * Whether playback just ran past segment `i`'s `pauseAt`: true once per crossing, never on a
 * seek back.
 */
export function crossedPause(
	segments: readonly Timed[],
	i: number,
	prevMs: number,
	ms: number
): boolean {
	const at = pauseAt(segments, i);
	return at !== undefined && prevMs < at && ms >= at;
}

export function nextTimed(segments: readonly Timed[], i: number): number {
	for (let n = Math.max(i, -1) + 1; n < segments.length; n += 1) {
		if (timed(segments[n])) return n;
	}
	return -1;
}

export function prevTimed(segments: readonly Timed[], i: number): number {
	for (let p = Math.min(i, segments.length) - 1; p >= 0; p -= 1) {
		if (timed(segments[p])) return p;
	}
	return -1;
}

export function firstTimed(segments: readonly Timed[]): number {
	return nextTimed(segments, -1);
}

export function startOf(segments: readonly Timed[], i: number): number | undefined {
	const segment = segments[i];
	return timed(segment) ? segment.start : undefined;
}
