/** Playing one span of a recording, such as a subtitle cue on its own. */

/** Padding either side of a cue: its timings are a subtitler's, not the speech's. */
export const SPAN_PAD_MS = 250;

export function paddedSpan(start: number, end: number): { from: number; to: number } {
	return { from: Math.max(0, start - SPAN_PAD_MS), to: end + SPAN_PAD_MS };
}

/** Whether playback just ran past `to`: true once per crossing, never on a seek back. */
export function crossedStop(to: number, prevMs: number, ms: number): boolean {
	return prevMs < to && ms >= to;
}
