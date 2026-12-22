/** The sync client is Rust (`crates/sapling-sync`); this lends it `fetch` and the store. */
import { callStore } from '$lib/db/backend';
import { PHRASE_LENGTH, type Sync } from '$lib/db/generated/sync';
import { mintPhrase as mintInCore, sync } from '$lib/db/wasm/sapling_core';
import { loadWindowCore } from '$lib/db/window-core';

export { BAD_PHRASE } from '$lib/db/generated/sync';
export { formatPhrase, isValidPhrase, normalizePhrase } from '$lib/db/wasm/sapling_core';

export function mintPhrase(): string {
	return mintInCore(crypto.getRandomValues(new Uint8Array(PHRASE_LENGTH)));
}

/** The core's transport over `fetchImpl`; a rejection means no response at all. */
export function requester(fetchImpl: typeof fetch) {
	return async (json: string): Promise<string> => {
		const { method, url, headers, body } = JSON.parse(json) as {
			method: string;
			url: string;
			headers: Record<string, string>;
			body?: string;
		};
		const response = await fetchImpl(url, { method, headers, body });
		return JSON.stringify({ status: response.status, body: await response.text() });
	};
}

/** A failed cycle is an outcome; only a store that will not open rejects. */
export async function callSync<M extends keyof Sync>(
	method: M,
	args: Parameters<Sync[M]>[0],
	fetchImpl: typeof fetch = fetch
): Promise<Awaited<ReturnType<Sync[M]>>> {
	await loadWindowCore();
	const answer = await sync(method, JSON.stringify([args]), requester(fetchImpl), callStore);
	return JSON.parse(answer) as Awaited<ReturnType<Sync[M]>>;
}
