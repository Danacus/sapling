import { runSync } from '$lib/sync';
import { pushTaal } from '$lib/taal';

import { singleFlight } from './flight';

/**
 * Talks to every service this device is connected to; call it whenever study
 * ends and forget it. Sync first: what it pulls, Taal sends on in the same pass.
 */
export const syncRemotes: () => Promise<void> = singleFlight(async () => {
	await runSync();
	await pushTaal();
});
