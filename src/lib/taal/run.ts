import { listProfiles } from '$lib/db';
import type { TaalOutcome } from '$lib/db/generated/index';
import { errorMessage } from '$lib/errors';
import { singleFlight } from '$lib/remotes/flight';

import { getPushedThrough, getTaalCode, recordTaalOutcome, setPushedThrough } from './config';
import { callTaal } from './core';

/** What one push did; `undefined` when there was no code or no profile to push as. */
export type TaalRun = TaalOutcome | undefined;

const push = singleFlight(pushNow);

/** Pushes now, or after the push already running. Never throws. */
export function pushTaal(fetchImpl: typeof fetch = fetch): Promise<TaalRun> {
	return push(fetchImpl);
}

async function pushNow(fetchImpl: typeof fetch): Promise<TaalRun> {
	const code = getTaalCode();
	if (!code) return undefined;
	let outcome: TaalOutcome;
	try {
		const profile = (await listProfiles()).find((entry) => entry.active)?.id;
		if (!profile) return undefined;
		const pushedThrough = getPushedThrough(code, profile);
		outcome = await callTaal(
			'pushTaal',
			{ code, profile, now: Date.now(), ...(pushedThrough === undefined ? {} : { pushedThrough }) },
			fetchImpl
		);
		// Changed or cleared mid-push: this watermark must not land on the new code.
		if (getTaalCode() !== code) return outcome;
		if (outcome.status === 'ok' && outcome.pushedThrough !== undefined) {
			setPushedThrough(code, profile, outcome.pushedThrough);
		}
	} catch (cause) {
		outcome = { status: 'failed', sent: 0, message: errorMessage(cause, 'Taal push failed.') };
	}
	recordTaalOutcome(outcome);
	return outcome;
}
