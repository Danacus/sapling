import { readKey, writeKey } from '$lib/storage';

import { isValidPhrase, mintPhrase, normalizePhrase } from './core';
import { SYNC_URL } from './url';

/** The phrase names the room and is a secret; the switch leaves it alone, so on rejoins the same room. */
const PHRASE_KEY = 'll.sync.phrase';
const ENABLED_KEY = 'll.sync.enabled';

export function isSyncAvailable(): boolean {
	return SYNC_URL !== undefined;
}

export function getSyncPhrase(): string | undefined {
	return validPhrase(readKey(PHRASE_KEY) ?? '');
}

/** Adopts a typed phrase; answers it as stored, or `undefined` when it is none or was not kept. */
export function setSyncPhrase(raw: string): string | undefined {
	const phrase = validPhrase(raw);
	if (!phrase) return undefined;
	writeKey(PHRASE_KEY, phrase);
	return getSyncPhrase() === phrase ? phrase : undefined;
}

export function clearSyncPhrase(): void {
	writeKey(PHRASE_KEY, undefined);
	writeKey(ENABLED_KEY, undefined);
}

export function isSyncEnabled(): boolean {
	return isSyncAvailable() && readKey(ENABLED_KEY) === '1' && getSyncPhrase() !== undefined;
}

/**
 * Turning it on mints a phrase if there is none, and stays off if the phrase
 * cannot be kept: a new one every boot would join a new empty room each time.
 */
export function setSyncEnabled(enabled: boolean): void {
	const on = enabled && (getSyncPhrase() ?? setSyncPhrase(mintPhrase())) !== undefined;
	if (on || !enabled) writeKey(ENABLED_KEY, on ? '1' : undefined);
}

function validPhrase(raw: string): string | undefined {
	const phrase = normalizePhrase(raw);
	return isValidPhrase(phrase) ? phrase : undefined;
}
