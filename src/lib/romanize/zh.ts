/**
 * Mandarin through `pinyin-pro`. Never romanize a term alone: 行 is háng in 银行 and xíng in 自行车,
 * so the whole text is romanized once and sliced after.
 */

import { pinyin } from 'pinyin-pro';

import { segmentWords } from '$lib/text';
import type { RomanizedToken, Romanizer } from './types';

/** One row per character, runs of non-Chinese merged. The library does not export this type. */
interface PinyinEntry {
	readonly origin: string;
	readonly pinyin: string;
	readonly isZh: boolean;
}

/** A term worth matching: Han script only, so Latin or mixed terms are skipped. */
const PURE_HAN = /^\p{Script=Han}+$/u;

/** Longest first, so 中国人 wins over 中国. */
function prepareTerms(terms: readonly string[]): string[] {
	const seen = new Set<string>();
	for (const term of terms) {
		const trimmed = term.trim();
		if (trimmed && PURE_HAN.test(trimmed)) seen.add(trimmed);
	}
	return [...seen].sort((a, b) => b.length - a.length);
}

/**
 * How many entries from `start` a term covers, or `0`. Rebuilt from the entries: a Han
 * character outside the BMP is two UTF-16 units but one entry.
 */
function termSpanAt(
	entries: readonly PinyinEntry[],
	start: number,
	terms: readonly string[]
): number {
	for (const term of terms) {
		let text = '';
		let end = start;
		while (end < entries.length && entries[end].isZh && text.length < term.length) {
			text += entries[end].origin;
			end++;
		}
		if (text === term) return end - start;
	}
	return 0;
}

function readingOf(entries: readonly PinyinEntry[], start: number, end: number): string | null {
	const parts: string[] = [];
	for (let i = start; i < end; i++) {
		if (entries[i].pinyin) parts.push(entries[i].pinyin);
	}
	return parts.length > 0 ? parts.join(' ') : null;
}

/** Where each entry starts, in code points: a Latin run is one entry of many characters. */
function entryOffsets(entries: readonly PinyinEntry[]): number[] {
	const offsets: number[] = [];
	let pos = 0;
	for (const entry of entries) {
		offsets.push(pos);
		pos += [...entry.origin].length;
	}
	offsets.push(pos);
	return offsets;
}

/**
 * `ends[k]` is where ICU's segment covering character `k` finishes, for the spans no term
 * claims.
 */
function segmentEnds(text: string): number[] {
	const ends: number[] = [];
	let pos = 0;
	for (const segment of segmentWords(text, 'zh')) {
		const length = [...segment.text].length;
		pos += length;
		for (let k = 0; k < length; k++) ends.push(pos);
	}
	return ends;
}

/**
 * Splits `text` into tokens carrying their pinyin: the learner's terms first, ICU's words
 * otherwise. Concatenated, they reproduce `text`.
 */
export function tokenizeMandarin(text: string, terms: readonly string[] = []): RomanizedToken[] {
	if (!text) return [];

	const entries: readonly PinyinEntry[] = pinyin(text, { type: 'all', nonZh: 'consecutive' });
	const prepared = prepareTerms(terms);
	const offsets = entryOffsets(entries);
	const ends = segmentEnds(text);

	const tokens: RomanizedToken[] = [];
	let i = 0;
	while (i < entries.length) {
		const entry = entries[i];
		if (!entry.isZh) {
			tokens.push({ text: entry.origin, reading: null });
			i++;
			continue;
		}

		const span = termSpanAt(entries, i, prepared);
		let end: number;
		if (span > 0) {
			end = i + span;
		} else {
			const limit = ends[offsets[i]] ?? offsets[i] + 1;
			end = i + 1;
			while (end < entries.length && entries[end].isZh && offsets[end] < limit) end++;
		}

		let word = '';
		for (let j = i; j < end; j++) word += entries[j].origin;
		tokens.push({ text: word, reading: readingOf(entries, i, end) });
		i = end;
	}
	return tokens;
}

export const zhRomanizer: Romanizer = {
	tokenize: tokenizeMandarin
};
