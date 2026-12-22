import { loadWindowCore } from '$lib/db/window-core';

export const ssr = false;
export const prerender = false;

// The challenge decisions are synchronous calls into the wasm core, so it is
// instantiated before the first page renders.
export async function load(): Promise<Record<string, never>> {
	await loadWindowCore();
	return {};
}
