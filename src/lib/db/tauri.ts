/**
 * The window's `Backend` inside the Tauri shell. Tauri promises no order between commands, so
 * each call is chained behind the last: an unawaited write lands before the next read.
 */
import { backendOver } from './client';
import type { Backend } from './protocol';

export async function openTauriBackend(): Promise<Backend> {
	const { invoke } = await import('@tauri-apps/api/core');

	// Never rejects, so a failed call does not hold up the next one.
	let last: Promise<unknown> = Promise.resolve();
	const inOrder = <T>(call: () => Promise<T>): Promise<T> => {
		const result = last.then(call);
		last = result.catch(() => undefined);
		return result;
	};

	const backend = backendOver((method, args) =>
		inOrder(async () => {
			// `undefined` arrives as `null`: JSON cannot say it.
			const answer = await invoke<string | null>('dispatch', {
				method,
				args: JSON.stringify(args)
			}).catch((error: unknown) => {
				throw new Error(String(error));
			});
			return answer === null ? undefined : (JSON.parse(answer) as unknown);
		})
	);
	// The host answers every call with the reason its file would not open.
	await backend.getPullCursor();
	return backend;
}
