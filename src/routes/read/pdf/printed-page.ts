import type { OcrLine, OcrProgress } from '$lib/ocr';
import type { ReadingWord } from '$lib/reading/annotate';
import { inTargetScript } from '$lib/text';

type Maturity = NonNullable<ReadingWord['maturity']>;

/** A line scored under this may be misread, and is outlined. */
const UNSURE_SCORE = 0.8;
/** Under this the recognizer was reading a picture: printed lines score 0.9 and up. */
const PICTURE_SCORE = 0.5;

export function textLinesOf(lines: readonly OcrLine[]): OcrLine[] {
	return lines.filter((line) => line.score >= PICTURE_SCORE);
}

export function isUnsure(line: OcrLine): boolean {
	return line.score < UNSURE_SCORE;
}

export function forTarget(words: readonly ReadingWord[], tag: string | undefined): ReadingWord[] {
	return words.map((word) =>
		!word.key || inTargetScript(word.text, tag)
			? word
			: { text: word.text, reading: word.reading, status: 'plain' }
	);
}

export function fileTitle(file: { name: string }): string {
	const name = file.name.trim();
	const dot = name.lastIndexOf('.');
	return dot > 0 ? name.slice(0, dot) : name;
}

export function legendOf(lines: readonly (readonly ReadingWord[])[]): Record<Maturity, number> {
	const seen = new Map<string, Maturity>();
	for (const word of lines.flat()) {
		if (word.itemId && word.maturity) seen.set(word.itemId, word.maturity);
	}
	const counts: Record<Maturity, number> = { solid: 0, young: 0, new: 0 };
	for (const maturity of seen.values()) counts[maturity] += 1;
	return counts;
}

/** A rectangle as percentages of the page, so a zoom moves nothing. */
export interface PageBox {
	left: number;
	top: number;
	width: number;
	height: number;
}

interface Size {
	width: number;
	height: number;
}

function percent(x: number, y: number, w: number, h: number, size: Size): PageBox {
	return {
		left: (x / size.width) * 100,
		top: (y / size.height) * 100,
		width: (w / size.width) * 100,
		height: (h / size.height) * 100
	};
}

export function boxOf({ box }: OcrLine, size: Size): PageBox {
	return percent(box.x, box.y, box.w, box.h, size);
}

export interface PlacedWord extends PageBox {
	word: ReadingWord;
	line: number;
	offset: number;
}

/** Every tappable word over its glyphs; a missing edge falls back to its line's end. */
export function placeWords(
	lines: readonly OcrLine[],
	words: readonly (readonly ReadingWord[])[],
	size: Size
): PlacedWord[] {
	return lines.flatMap(({ box, edges }, line) => {
		let at = 0;
		return (words[line] ?? []).flatMap((word) => {
			const offset = at;
			at += word.text.length;
			if (!word.key) return [];
			const left = edges[offset] ?? box.x;
			const right = edges[at] ?? box.x + box.w;
			return [
				{ word, line, offset, ...percent(left, box.y, Math.max(1, right - left), box.h, size) }
			];
		});
	});
}

export interface ReadingSteps {
	/** Bytes per model file fetched this time; empty when every one was cached. */
	downloads: Record<string, { done: number; total: number }>;
	starting: boolean;
	/** Lines read; absent until the detector has run. */
	lines?: { done: number; total: number };
}

export const NO_STEPS: ReadingSteps = { downloads: {}, starting: false };

export function foldProgress(
	steps: ReadingSteps,
	{ stage, done, total }: OcrProgress
): ReadingSteps {
	const file = /^Downloading (.+)$/.exec(stage)?.[1];
	if (file) return { ...steps, downloads: { ...steps.downloads, [file]: { done, total } } };
	if (stage === 'Starting the models') return { ...steps, starting: true };
	if (stage === 'Reading lines') return { ...steps, starting: true, lines: { done, total } };
	return steps;
}

/** The download as one row; the total is 0 until every file has said its size. */
export function downloadOf(
	steps: ReadingSteps
): { done: number; total: number; finished: boolean } | undefined {
	const files = Object.values(steps.downloads);
	if (files.length === 0) return undefined;
	const sum = (of: 'done' | 'total') => files.reduce((all, file) => all + file[of], 0);
	return {
		done: sum('done'),
		total: files.every((file) => file.total > 0) ? sum('total') : 0,
		finished: steps.starting
	};
}
