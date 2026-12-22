/**
 * The transcript lands in the input, never in the send: a mishearing is a typo the learner
 * fixes first.
 */

import { spanGap } from '$lib/text';

/**
 * `existing` with `transcript` appended, joined the way the script joins words. An empty one
 * changes nothing, so it is safe to call on every interim result.
 */
export function appendDictation(existing: string, transcript: string): string {
	const heard = transcript.trim();
	if (!heard) return existing;

	// Trailing whitespace is the learner's, but the gap is the script's call.
	const base = existing.trimEnd();
	if (!base) return heard;

	return base + spanGap(base, heard) + heard;
}
