import { errorMessage } from '$lib/errors';

export interface Load<T> {
	/** What `read` answered; `undefined` while loading. Assignable, for local edits. */
	data: T | undefined;
	readonly error: string;
	/** Reads again with the old data still on screen; a failure is the caller's. */
	refresh(): Promise<void>;
}

/**
 * What a page reads before it can draw; call it during setup and hand the result to
 * `Loaded.svelte`. State `read` touches synchronously is tracked and starts it over;
 * `undefined` keeps the spinner.
 */
export function load<T>(read: () => Promise<T | undefined>, fallback: string): Load<T> {
	let data = $state.raw<T>();
	let error = $state('');
	let turn = 0;

	async function refresh() {
		const mine = ++turn;
		try {
			const next = await read();
			if (mine === turn) data = next;
		} catch (cause) {
			// Overtaken by a newer read, whose outcome is the one that counts.
			if (mine === turn) throw cause;
		}
	}

	$effect(() => {
		data = undefined;
		error = '';
		refresh().catch((cause) => (error = errorMessage(cause, fallback)));
		return () => {
			turn++;
		};
	});

	return {
		get data() {
			return data;
		},
		set data(next) {
			data = next;
		},
		get error() {
			return error;
		},
		refresh
	};
}
