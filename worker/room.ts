/**
 * A room is named by a hash of its phrase, so the phrase never reaches a room name and there is
 * no user table. It may still appear in request logs.
 */
import { isValidPhrase, normalizePhrase } from './phrase';

/** Domain separation. Bumping `v1` moves every learner to a new room. */
const DERIVATION_PREFIX = 'sapling:sync:v1:';

/**
 * The room a phrase names. A malformed one is refused: hashed, a typo would open an empty room
 * and look like lost data.
 */
export async function roomIdForPhrase(raw: string): Promise<string | undefined> {
	const phrase = normalizePhrase(raw);
	if (!isValidPhrase(phrase)) return undefined;

	const bytes = new TextEncoder().encode(DERIVATION_PREFIX + phrase);
	const digest = await crypto.subtle.digest('SHA-256', bytes);
	return [...new Uint8Array(digest)].map((byte) => byte.toString(16).padStart(2, '0')).join('');
}
