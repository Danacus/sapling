/**
 * The Worker's copy of the client's phrase rules (`crates/sapling-sync/src/phrase.rs`). A
 * disagreement would be two rooms, so `fixtures/phrases.json` there pins both.
 */

/** Crockford base32: 10 digits + 22 letters, minus `I`, `L`, `O`, `U`. */
const ALPHABET = '0123456789ABCDEFGHJKMNPQRSTVWXYZ';

export const PHRASE_LENGTH = 20;

/** Upper-cased, everything but `0-9A-Z` dropped, `I`/`L` read as `1` and `O` as `0`. */
export function normalizePhrase(raw: string): string {
	return raw
		.toUpperCase()
		.replace(/[^0-9A-Z]/g, '')
		.replace(/[IL]/g, '1')
		.replace(/O/g, '0');
}

/** Whether a *normalised* phrase is one the client could have minted. */
export function isValidPhrase(phrase: string): boolean {
	return phrase.length === PHRASE_LENGTH && [...phrase].every((char) => ALPHABET.includes(char));
}
