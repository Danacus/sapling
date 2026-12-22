/**
 * The spans of active study a `studied` event records. Active is visible, and either touched in
 * the last IDLE_MS or playing.
 */

/** No input for this long, and nothing playing, is idle. */
export const IDLE_MS = 2 * 60_000;
/** A span this long is written and a new one started. */
export const SPAN_CAP_MS = 5 * 60_000;
/** Spans shorter than this are not written. */
export const MIN_SPAN_MS = 5_000;

export interface StudySpan {
	at: number;
	ms: number;
}

export type StudySignal =
	| { kind: 'input' }
	| { kind: 'playing'; playing: boolean }
	| { kind: 'visible'; visible: boolean }
	/** Settle what the passing time decided (idle, the cap). */
	| { kind: 'tick' }
	| { kind: 'leave' };

interface StudyState {
	visible: boolean;
	playing: boolean;
	lastInput?: number;
	start?: number;
}

/** Until when the learner counts as active, given nothing else happens. */
function activeUntil(state: StudyState): number {
	if (!state.visible) return -Infinity;
	if (state.playing) return Infinity;
	return state.lastInput === undefined ? -Infinity : state.lastInput + IDLE_MS;
}

/**
 * One signal at `now`: settle the open span under the conditions that held until
 * now, then apply the signal. Returns the spans closed, oldest first.
 */
function stepStudy(
	state: StudyState,
	signal: StudySignal,
	now: number
): { state: StudyState; spans: StudySpan[] } {
	const spans: StudySpan[] = [];
	const emit = (at: number, ms: number) => {
		if (ms >= MIN_SPAN_MS) spans.push({ at, ms });
	};
	const next: StudyState = { ...state };

	if (next.start !== undefined) {
		const end = Math.min(now, activeUntil(next));
		while (end - next.start >= SPAN_CAP_MS) {
			emit(next.start, SPAN_CAP_MS);
			next.start += SPAN_CAP_MS;
		}
		if (end < now) {
			emit(next.start, end - next.start);
			next.start = undefined;
		}
	}

	let boundary = false;
	switch (signal.kind) {
		case 'input':
			next.lastInput = now;
			break;
		case 'playing':
			boundary = next.playing && !signal.playing;
			next.playing = signal.playing;
			break;
		case 'visible':
			boundary = next.visible && !signal.visible;
			next.visible = signal.visible;
			break;
		case 'leave':
			boundary = true;
			next.visible = false;
			next.playing = false;
			next.lastInput = undefined;
			break;
		case 'tick':
			break;
	}

	if (next.start !== undefined && (boundary || activeUntil(next) <= now)) {
		emit(next.start, now - next.start);
		next.start = undefined;
	}
	if (next.start === undefined && activeUntil(next) > now) next.start = now;
	return { state: next, spans };
}

export function studyTracker(options: {
	now: () => number;
	write: (span: StudySpan) => void;
	visible: boolean;
}): { signal(signal: StudySignal): void } {
	let state: StudyState = { visible: options.visible, playing: false };
	return {
		signal(signal) {
			const step = stepStudy(state, signal, options.now());
			state = step.state;
			for (const span of step.spans) options.write(span);
		}
	};
}
