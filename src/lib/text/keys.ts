/**
 * Word keys, spelled as in `crates/sapling-challenges/src/vocabulary.rs`. Tones are never
 * folded: they tell 长 cháng from 长 zhǎng, two cards with one term.
 */
/** The same spelling: trimmed, NFC, lower-cased, spaces collapsed. No diacritic is folded. */
export function termKey(s: string): string {
	return s.trim().normalize('NFC').toLowerCase().replace(/\s+/g, ' ');
}

/** The same reading: as a term, with all spacing gone, since writers space syllables differently. */
export function readingKey(s: string): string {
	return s.trim().normalize('NFC').toLowerCase().replace(/\s+/g, '');
}

/** One card where there is no id: its spelling, plus its reading when it has one. */
export function cardKey(term: string, romanization?: string | null): string {
	const key = termKey(term);
	const reading = romanization ? readingKey(romanization) : '';
	return reading ? `${key} ${reading}` : key;
}
