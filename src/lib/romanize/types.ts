/** A leaf module, so the registry never imports an implementation statically. */

/** One cell of target text with its Latin reading. */
export interface RomanizedToken {
	/** Verbatim: every token's `text` concatenated is the input. */
	text: string;
	/** `null` when there is nothing to romanize, never for a failure. */
	reading: string | null;
}

export interface Romanizer {
	/**
	 * `text` as tokens grouped to match `terms` where they occur. Romanizes the whole text in one
	 * pass: readings depend on context.
	 */
	tokenize(text: string, terms?: readonly string[]): RomanizedToken[];
}
