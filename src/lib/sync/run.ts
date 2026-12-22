import type {
	PairOutcome,
	SyncOutcome as CoreOutcome,
	SyncProbeResult
} from '$lib/db/generated/index';
import { errorMessage } from '$lib/errors';
import { singleFlight } from '$lib/remotes/flight';
import { readRecord, writeKey } from '$lib/storage';

import { getSyncPhrase, isSyncEnabled, setSyncEnabled, setSyncPhrase } from './config';
import { BAD_PHRASE, callSync } from './core';
import { SYNC_URL } from './url';

/** What one cycle did. `skipped`: sync is off here, so nothing ran. */
type SyncOutcome = CoreOutcome & { skipped?: boolean };

interface SyncRecord {
	at: number;
	ok: boolean;
	message: string;
}

const LAST_KEY = 'll.sync.last';

/** Chains every sync job, so pairing never races a cycle under another phrase. */
let tail: Promise<unknown> = Promise.resolve();
function exclusive<T>(job: () => Promise<T>): Promise<T> {
	const next = tail.then(job, job);
	tail = next.catch(() => undefined);
	return next;
}

const cycle = singleFlight((fetchImpl: typeof fetch) => exclusive(() => cycleNow(fetchImpl)));

/** Runs a cycle now, or once more after the one already running. Never throws. */
export function runSync(fetchImpl: typeof fetch = fetch): Promise<SyncOutcome> {
	return cycle(fetchImpl);
}

async function cycleNow(fetchImpl: typeof fetch): Promise<SyncOutcome> {
	const phrase = getSyncPhrase();
	if (!isSyncEnabled() || !SYNC_URL || !phrase) {
		return { ok: false, skipped: true, pushed: 0, pulled: 0, summary: 'Sync is off.' };
	}
	let outcome: SyncOutcome;
	try {
		outcome = await callSync('runSync', { url: SYNC_URL, phrase }, fetchImpl);
	} catch (cause) {
		// The store failed to open: the cycle never started.
		const message = errorMessage(cause, 'Sync failed.');
		outcome = { ok: false, pushed: 0, pulled: 0, message, summary: message };
	}
	const entry: SyncRecord = { at: Date.now(), ok: outcome.ok, message: outcome.summary };
	writeKey(LAST_KEY, JSON.stringify(entry));
	return outcome;
}

/** Adopts `raw` as this device's phrase, syncs once, and says whether a profile came with it. */
export async function pairDevice(
	raw: string,
	fetchImpl: typeof fetch = fetch
): Promise<PairOutcome> {
	const phrase = setSyncPhrase(raw);
	if (!phrase) return { ok: false, paired: false, message: BAD_PHRASE };
	setSyncEnabled(true);
	const url = SYNC_URL;
	if (!isSyncEnabled() || !url) {
		return { ok: false, paired: false, message: 'Could not sync this device.' };
	}
	return exclusive(async () => {
		try {
			return await callSync('pairDevice', { url, phrase }, fetchImpl);
		} catch (cause) {
			return { ok: false, paired: false, message: errorMessage(cause, 'Sync failed.') };
		}
	});
}

export function probeSync(
	url: string,
	phrase: string,
	fetchImpl: typeof fetch = fetch
): Promise<SyncProbeResult> {
	return callSync('probeSync', { url, phrase }, fetchImpl);
}

export function lastSyncOutcome(): SyncRecord | undefined {
	const { at, ok, message } = readRecord(LAST_KEY) ?? {};
	return typeof at === 'number' && typeof ok === 'boolean' && typeof message === 'string'
		? { at, ok, message }
		: undefined;
}
