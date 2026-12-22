/**
 * The process-wide backend: the database Worker in a browser, the native core in a Tauri shell.
 * Both are dynamic imports, so node never loads either.
 */
import { inTauri } from '$lib/platform';

import type { Backend, BackendMethod } from './protocol';

export const BUSY_MESSAGE = 'Sapling is already open in another tab.';

/** The one thing every browser's wording shares when another tab holds the database file. */
export function isSahPoolBusy(reason: string): boolean {
	return reason.includes('NoModificationAllowedError');
}

let pending: Promise<Backend> | undefined;

/** Opens the backend, once. Rejects with BUSY_MESSAGE when another tab holds the database. */
export function ready(): Promise<Backend> {
	pending ??= (async () => {
		if (inTauri()) return (await import('./tauri')).openTauriBackend();
		const [{ openWorkerBackend }, { getDeviceId }] = await Promise.all([
			import('./client'),
			import('$lib/device')
		]);
		return openWorkerBackend(getDeviceId());
	})();
	return pending;
}

/**
 * The store handle the window's wasm calls reach the core through: one method
 * by name, arguments and answer as JSON.
 */
export async function callStore(method: string, args: string): Promise<string | undefined> {
	const backend = await ready();
	const call = backend[method as BackendMethod] as (...args: unknown[]) => Promise<unknown>;
	return JSON.stringify(await call(...(JSON.parse(args) as unknown[])));
}

export function setBackendForTesting(backend: Backend | undefined): void {
	pending = backend === undefined ? undefined : Promise.resolve(backend);
}
