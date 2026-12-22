/**
 * The lock every challenge component answers behind: committed once per
 * challenge, released with the component's own state when the id changes.
 */

interface AnswerLock {
	readonly locked: boolean;
	/** Call it once, immediately before `onanswer`. */
	commit(): void;
}

/**
 * Call it during component initialisation. `challengeId` is a function so that
 * the read is tracked; `reset` runs on first render too.
 */
export function createAnswerLock(challengeId: () => string, reset?: () => void): AnswerLock {
	let locked = $state(false);

	$effect(() => {
		void challengeId();
		locked = false;
		reset?.();
	});

	return {
		get locked() {
			return locked;
		},
		commit() {
			locked = true;
		}
	};
}
