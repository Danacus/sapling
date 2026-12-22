import { getApiKey } from '$lib/db/settings';
import { readKey } from '$lib/storage';

/** The mock with a key present: set by hand in devtools, to walk the keyed screens for free. */
export function isMockForced(): boolean {
	return readKey('ll.mockMode') === '1';
}

export function isMockMode(): boolean {
	return isMockForced() || !getApiKey();
}
