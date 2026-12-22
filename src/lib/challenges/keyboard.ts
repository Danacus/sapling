/**
 * Keys for "pick one of N, then commit": a digit selects, Enter commits, and picking never
 * commits by itself.
 */

export interface KeyChord {
	key: string;
	metaKey: boolean;
	ctrlKey: boolean;
	altKey: boolean;
}

export interface ChoiceKeyState {
	/** Digits above it are ignored, not clamped. */
	count: number;
	locked: boolean;
	hasSelection: boolean;
}

type ChoiceKeyAction = { kind: 'ignore' } | { kind: 'select'; index: number } | { kind: 'submit' };

const IGNORE: ChoiceKeyAction = { kind: 'ignore' };

/** `ignore` means the key was not ours: leave the event alone. */
export function choiceKeyAction(event: KeyChord, state: ChoiceKeyState): ChoiceKeyAction {
	if (state.locked || event.metaKey || event.ctrlKey || event.altKey) return IGNORE;

	const digit = Number.parseInt(event.key, 10);
	if (digit >= 1 && digit <= state.count) return { kind: 'select', index: digit - 1 };

	if (event.key === 'Enter' && state.hasSelection) return { kind: 'submit' };

	return IGNORE;
}
