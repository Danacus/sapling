import type { ConversationCorrection as Correction } from '$lib/db/generated/index';
import { foldDiacritics, spanGap } from '$lib/text';

type DiffKind = 'same' | 'removed' | 'added';

interface DiffSpan {
	kind: DiffKind;
	text: string;
}

/** Scripts written without spaces, where a character is the unit. Korean spaces its words. */
const UNSPACED =
	'\\p{Script=Han}\\p{Script=Hiragana}\\p{Script=Katakana}\\p{Script=Thai}\\p{Script=Lao}\\p{Script=Khmer}\\p{Script=Myanmar}';

const TOKEN = new RegExp(`[${UNSPACED}]|[^\\s${UNSPACED}]+`, 'gu');

function tokens(text: string): string[] {
	return text.match(TOKEN) ?? [];
}

function looseKey(word: string): string {
	return foldDiacritics(word.toLowerCase()).replace(/['’ʼ-]/g, '');
}

/**
 * Spans in reading order, a replaced word as `removed` then `added`. Exact,
 * capitals and accents included, unless both sides are a `romanized` reading.
 */
export function diffCorrection(typed: string, corrected: string, romanized = false): DiffSpan[] {
	const a = tokens(typed);
	const b = tokens(corrected);
	const key = (word: string) => (romanized ? looseKey(word) : word);
	const ka = a.map(key);
	const kb = b.map(key);

	// Longest common subsequence, filled from the back so the walk goes forward.
	const lcs: number[][] = Array.from({ length: a.length + 1 }, () =>
		new Array<number>(b.length + 1).fill(0)
	);
	for (let i = a.length - 1; i >= 0; i--) {
		for (let j = b.length - 1; j >= 0; j--) {
			lcs[i][j] = ka[i] === kb[j] ? lcs[i + 1][j + 1] + 1 : Math.max(lcs[i + 1][j], lcs[i][j + 1]);
		}
	}

	const spans: DiffSpan[] = [];
	const push = (kind: DiffKind, word: string) => {
		const last = spans.at(-1);
		if (last?.kind === kind) last.text += spanGap(last.text, word) + word;
		else spans.push({ kind, text: word });
	};

	let i = 0;
	let j = 0;
	while (i < a.length || j < b.length) {
		if (i < a.length && j < b.length && ka[i] === kb[j]) {
			push('same', a[i++]);
			j++;
		} else if (j >= b.length || (i < a.length && lcs[i + 1][j] >= lcs[i][j + 1])) {
			push('removed', a[i++]);
		} else {
			push('added', b[j++]);
		}
	}
	return spans;
}

const LATIN_LETTERS = /\p{Script=Latin}/gu;
const NON_LATIN_LETTERS = /[^\P{L}\p{Script=Latin}]/gu;

function countMatches(text: string, pattern: RegExp): number {
	return text.match(pattern)?.length ?? 0;
}

/**
 * The side of a correction to align against: its reading when the learner typed
 * mostly Latin for a script that is not (`ni yao shenme`), else its text.
 */
export function alignedForm(typed: string, corrected: Correction['corrected']): string {
	const romanized =
		countMatches(typed, LATIN_LETTERS) > countMatches(typed, NON_LATIN_LETTERS) &&
		countMatches(corrected.text, NON_LATIN_LETTERS) > 0;
	return corrected.reading && romanized ? corrected.reading : corrected.text;
}

export function correctionSpans(typed: string, { corrected }: Correction): DiffSpan[] {
	const against = alignedForm(typed, corrected);
	return diffCorrection(typed, against, against !== corrected.text);
}
