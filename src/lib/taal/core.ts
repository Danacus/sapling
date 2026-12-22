/** The Taal client is Rust (`crates/sapling-taal`); this lends it `fetch` and the store. */
import { callStore } from '$lib/db/backend';
import type { Taal } from '$lib/db/generated/taal';
import { taal } from '$lib/db/wasm/sapling_core';
import { loadWindowCore } from '$lib/db/window-core';
import { requester } from '$lib/sync/core';

export { BAD_CODE } from '$lib/db/generated/taal';
export { isTaalCode } from '$lib/db/wasm/sapling_core';

/** A refused or unreachable Taal is an outcome; only a store that will not open rejects. */
export async function callTaal<M extends keyof Taal>(
	method: M,
	args: Parameters<Taal[M]>[0],
	fetchImpl: typeof fetch = fetch
): Promise<Awaited<ReturnType<Taal[M]>>> {
	await loadWindowCore();
	const answer = await taal(method, JSON.stringify([args]), requester(fetchImpl), callStore);
	return JSON.parse(answer) as Awaited<ReturnType<Taal[M]>>;
}
