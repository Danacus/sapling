/**
 * How word tokens become a sentence. Chinese, Japanese and Thai write no spaces between words,
 * so it is not `join(' ')`.
 */

/** Hangul is absent on purpose: modern Korean spaces its words. */
const NO_SPACE_SCRIPT =
	/[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Thai}\p{Script=Lao}\p{Script=Khmer}\p{Script=Myanmar}]/u;

/** Punctuation that hugs the word before it: no space may be inserted in front. */
const CLINGS_LEFT = /^[)\]}»,.;:!?…、。，；：！？」』）】]/u;

/** Punctuation that hugs the word after it: no space may be inserted behind. */
const CLINGS_RIGHT = /[([{«¿¡「『（【]$/u;

export function usesInterWordSpaces(text: string): boolean {
	return !NO_SPACE_SCRIPT.test(text);
}

/** Languages written without spaces between words, by primary subtag. */
const SPACELESS = new Set(['zh', 'cmn', 'yue', 'wuu', 'nan', 'ja', 'th', 'lo', 'km', 'my']);

/**
 * Whether `text` is in the target's kind of script: what keeps glosses and pinyin out of a
 * textbook page's words and a video's burnt-in subtitles.
 */
export function inTargetScript(text: string, tag: string | undefined): boolean {
	if (!tag) return true;
	const spaceless = SPACELESS.has(tag.toLowerCase().split('-')[0]);
	return spaceless !== usesInterWordSpaces(text);
}

export function isPunctuationOnly(text: string): boolean {
	return /^[\p{P}\p{S}\s]+$/u.test(text);
}

/**
 * One sentence from its tokens. Spacing is decided once from all of them, and punctuation
 * clings to its neighbour.
 */
export function joinTokens(tokens: readonly string[]): string {
	const parts = tokens.map((token) => token.trim()).filter((token) => token.length > 0);
	if (parts.length === 0) return '';
	if (!usesInterWordSpaces(parts.join(''))) return parts.join('');

	let out = parts[0];
	for (let i = 1; i < parts.length; i++) {
		const gap = CLINGS_LEFT.test(parts[i]) || CLINGS_RIGHT.test(out) ? '' : ' ';
		out += gap + parts[i];
	}
	return out.trim();
}

/**
 * What goes between two adjacent pieces of text: a space, unless either side's script writes
 * without them.
 */
export function spanGap(left: string, right: string): string {
	const before = [...left].pop() ?? '';
	const after = [...right][0] ?? '';
	return NO_SPACE_SCRIPT.test(before) || NO_SPACE_SCRIPT.test(after) ? '' : ' ';
}
