import { errorMessage } from '$lib/errors';

const SHOWN_MS = 2500;

/**
 * One button's work and how it went: busy, then "saved" for a moment or an
 * error until the next try. Draw it with `InlineStatus`.
 */
export class Action {
	busy = $state(false);
	status = $state<'idle' | 'saved' | 'error'>('idle');
	message = $state('');
	#timer: ReturnType<typeof setTimeout> | undefined;

	constructor(private readonly fallback = 'Something went wrong.') {}

	/** Runs `work` unless it is already running. A string it returns is shown. */
	async run(work: () => string | void | Promise<string | void>): Promise<void> {
		if (this.busy) return;
		this.busy = true;
		this.clear();
		try {
			const message = await work();
			if (message) this.succeed(message);
		} catch (cause) {
			this.fail(errorMessage(cause, this.fallback));
		} finally {
			this.busy = false;
		}
	}

	succeed(message: string) {
		this.clear();
		this.status = 'saved';
		this.message = message;
		this.#timer = setTimeout(() => this.clear(), SHOWN_MS);
	}

	fail(message: string) {
		this.clear();
		this.status = 'error';
		this.message = message;
	}

	clear() {
		clearTimeout(this.#timer);
		this.status = 'idle';
		this.message = '';
	}
}
