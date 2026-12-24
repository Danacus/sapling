/** What the learner sees when a text is opened, from the vocabulary as it stands now. */
import { hideReadingProbability, maturityOf } from '$lib/challenges/serve';
import type { Maturity } from '$lib/challenges/serve';
import type { GlossEntry } from '$lib/llm';
import type { RomanizationMode } from '$lib/prefs';
import type { RomanizedToken } from '$lib/romanize';
import { scriptStrengthOf } from '$lib/srs';
import { cardKey, isPunctuationOnly, readingKey } from '$lib/text';
import type { KnowledgeItem } from '$lib/types';
import { wordKey } from './tokenize';

/**
 * `tracked`: in the garden. `known`: a legacy mark, no longer made. `plain`:
 * everything else, punctuation included.
 */
type WordStatus = 'tracked' | 'known' | 'plain';

export interface ReadingWord {
	/** Verbatim: concatenating a line's words reproduces it. */
	text: string;
	/** `null` when there never was one, and when the mode took it away. */
	reading: string | null;
	/** Absent for whitespace and punctuation, which are not tappable. */
	key?: string;
	status: WordStatus;
	itemId?: string;
	maturity?: Maturity;
	gloss?: { term: string; meaning: string; reading?: string };
}

export type TokenizeFn = (text: string, terms?: readonly string[]) => RomanizedToken[];

export interface AnnotateContext {
	items: KnowledgeItem[];
	/** Terms with a legacy known mark. */
	knownTerms: string[];
	mode: RomanizationMode;
	/**
	 * Adaptive decisions by `cardKey`, so a word reads the same on every line.
	 * The caller creates one map per open text and keeps it across re-annotation.
	 */
	rolls: Map<string, boolean>;
	/** Injectable `[0,1)` source; defaults to `Math.random`. */
	rng?: () => number;
}

/** Vocabulary and known terms for the tokenizer, once per key, first spelling wins. */
export function termsFor(ctx: AnnotateContext): string[] {
	const terms = new Map<string, string>();
	for (const raw of [...ctx.items.map((item) => item.term), ...ctx.knownTerms]) {
		const term = raw.trim();
		if (term && !terms.has(wordKey(term))) terms.set(wordKey(term), term);
	}
	return [...terms.values()];
}

/**
 * Which of several same-spelling rows a token is, by the reading the tokenizer
 * derived in context (长 is `cháng` or `zhǎng`); the first when that says nothing.
 */
function pickByReading<T>(
	candidates: readonly T[] | undefined,
	readingOf: (row: T) => string | undefined,
	tokenReading: string | null
): T | undefined {
	const key = tokenReading ? readingKey(tokenReading) : '';
	const match = key
		? candidates?.find((row) => readingKey(readingOf(row) ?? '') === key)
		: undefined;
	return match ?? candidates?.[0];
}

function showsReading(item: KnowledgeItem, ctx: AnnotateContext): boolean {
	const key = cardKey(item.term, item.romanization);
	const cached = ctx.rolls.get(key);
	if (cached !== undefined) return cached;

	const show = (ctx.rng ?? Math.random)() >= hideReadingProbability(scriptStrengthOf(item));
	ctx.rolls.set(key, show);
	return show;
}

/** Annotates every line against one vocabulary, indexed once. */
export function annotateLines(
	lines: readonly string[],
	tokenize: TokenizeFn,
	ctx: AnnotateContext
): ReadingWord[][] {
	const terms = termsFor(ctx);
	const known = new Set(ctx.knownTerms.map(wordKey).filter(Boolean));
	const items = new Map<string, KnowledgeItem[]>();
	for (const item of ctx.items) {
		const key = wordKey(item.term);
		const same = items.get(key);
		if (same) same.push(item);
		else items.set(key, [item]);
	}

	const annotate = (token: RomanizedToken): ReadingWord => {
		if (isPunctuationOnly(token.text)) return { text: token.text, reading: null, status: 'plain' };

		const key = wordKey(token.text);
		const item = pickByReading(items.get(key), (row) => row.romanization, token.reading);
		const status: WordStatus = item ? 'tracked' : known.has(key) ? 'known' : 'plain';
		const shown =
			ctx.mode === 'adaptive'
				? item
					? showsReading(item, ctx)
					: status !== 'known'
				: ctx.mode === 'on';
		const word: ReadingWord = {
			text: token.text,
			reading: shown ? token.reading : null,
			key,
			status
		};
		if (!item) return word;
		return {
			...word,
			itemId: item.id,
			maturity: maturityOf(item),
			gloss: {
				term: item.term,
				meaning: item.meaning,
				...(item.romanization ? { reading: item.romanization } : {})
			}
		};
	};

	return lines.map((line) => tokenize(line, terms).map(annotate));
}

export function lookedUpGloss(
	word: ReadingWord,
	entries: readonly GlossEntry[]
): GlossEntry | undefined {
	if (!word.key) return undefined;
	const candidates = entries.filter((entry) => wordKey(entry.term) === word.key);
	return pickByReading(candidates, (entry) => entry.reading, word.reading);
}
