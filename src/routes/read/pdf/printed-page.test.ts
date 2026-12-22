import { describe, expect, it } from 'vitest';

import type { OcrLine } from '$lib/ocr';
import type { ReadingWord } from '$lib/reading/annotate';
import { inTargetScript } from '$lib/text';
import {
	boxOf,
	downloadOf,
	fileTitle,
	foldProgress,
	forTarget,
	isUnsure,
	legendOf,
	NO_STEPS,
	placeWords,
	textLinesOf
} from './printed-page';

function line(text: string, score = 0.95): OcrLine {
	return { text, box: { x: 0, y: 0, w: 100, h: 10 }, edges: [], score };
}

function tracked(text: string, itemId: string, maturity: ReadingWord['maturity']): ReadingWord {
	return { text, reading: null, key: text, status: 'tracked', itemId, maturity };
}

describe('fileTitle', () => {
	it('is the name without its extension', () => {
		expect(fileTitle({ name: 'HSK 1 Textbook.pdf' })).toBe('HSK 1 Textbook');
		expect(fileTitle({ name: 'scan.page.01.pdf' })).toBe('scan.page.01');
	});

	it('keeps a name with no extension or only a leading dot', () => {
		expect(fileTitle({ name: 'README' })).toBe('README');
		expect(fileTitle({ name: '.hidden' })).toBe('.hidden');
	});
});

describe('placing words', () => {
	const size = { width: 200, height: 100 };

	it('boxes a line in percentages of the page', () => {
		expect(boxOf(line('你好'), size)).toEqual({ left: 0, top: 0, width: 50, height: 10 });
	});

	it('cuts each keyed word out of its line at its edges', () => {
		const read: OcrLine = {
			text: '我 好',
			box: { x: 20, y: 10, w: 60, h: 20 },
			edges: [20, 40, 60, 80],
			score: 1
		};
		const words: ReadingWord[] = [
			{ text: '我', reading: null, key: '我', status: 'plain' },
			{ text: ' ', reading: null, status: 'plain' },
			{ text: '好', reading: null, key: '好', status: 'plain' }
		];
		const placed = placeWords([read], [words], size);
		expect(placed.map((at) => [at.word.text, at.offset, at.left, at.width])).toEqual([
			['我', 0, 10, 10],
			['好', 2, 30, 10]
		]);
		expect(placed[0]).toMatchObject({ line: 0, top: 10, height: 20 });
	});

	it("falls back to the line's ends where edges are missing", () => {
		const read: OcrLine = { text: '好', box: { x: 20, y: 0, w: 60, h: 10 }, edges: [], score: 1 };
		const [at] = placeWords(
			[read],
			[[{ text: '好', reading: null, key: '好', status: 'plain' }]],
			size
		);
		expect(at).toMatchObject({ left: 10, width: 30 });
	});
});

describe('legendOf', () => {
	it('counts distinct garden words per maturity, not occurrences', () => {
		const counts = legendOf([
			[tracked('你', 'a', 'solid'), { text: '，', reading: null, status: 'plain' }],
			[tracked('你', 'a', 'solid'), tracked('叫', 'b', 'young'), tracked('名字', 'c', 'new')],
			[
				tracked('叫', 'b', 'young'),
				{ text: '什么', reading: 'shénme', key: '什么', status: 'plain' }
			]
		]);
		expect(counts).toEqual({ solid: 1, young: 1, new: 1 });
	});

	it('is all zeroes for a page with nothing held', () => {
		expect(legendOf([])).toEqual({ solid: 0, young: 0, new: 0 });
	});
});

describe('unsure lines', () => {
	it('are the lines scored under 0.8', () => {
		expect([0.99, 0.79, 0.8, 0.5].map((score) => isUnsure(line('a', score)))).toEqual([
			false,
			true,
			false,
			true
		]);
	});

	it('leave out pictures read as text, which score under 0.5', () => {
		const kept = textLinesOf([
			line('a', 0.99),
			line('→口', 0.49),
			line('c', 0.5),
			line('雨', 0.17)
		]);
		expect(kept.map((l) => l.text)).toEqual(['a', 'c']);
	});
});

describe('the target script', () => {
	it('keeps CJK for a spaceless target and Latin for a spaced one', () => {
		expect(inTargetScript('什么', 'zh-CN')).toBe(true);
		expect(inTargetScript('Open your book.', 'zh-CN')).toBe(false);
		expect(inTargetScript('Dǎkāi shū.', 'zh')).toBe(false);
		expect(inTargetScript('meisje', 'nl')).toBe(true);
		expect(inTargetScript('什么', 'nl')).toBe(false);
		expect(inTargetScript('학생', 'ko')).toBe(true);
		expect(inTargetScript('anything', undefined)).toBe(true);
	});

	it('makes a word outside it plain text, and leaves the rest as they are', () => {
		const words: ReadingWord[] = [
			{ text: 'HSK', reading: null, key: 'hsk', status: 'plain' },
			{ text: '标准', reading: 'biāo zhǔn', key: '标准', status: 'plain' },
			{ text: ' ', reading: null, status: 'plain' }
		];
		const kept = forTarget(words, 'zh-CN');
		expect(kept[0]).toEqual({ text: 'HSK', reading: null, status: 'plain' });
		expect(kept[1]).toBe(words[1]);
		expect(kept[2]).toBe(words[2]);
	});
});

describe('reading steps', () => {
	it('folds each file’s download, then the start, then the lines', () => {
		let steps = foldProgress(NO_STEPS, {
			stage: 'Downloading detector',
			done: 2e6,
			total: 5e6
		});
		steps = foldProgress(steps, { stage: 'Downloading recognizer', done: 1e6, total: 16e6 });
		expect(downloadOf(steps)).toEqual({ done: 3e6, total: 21e6, finished: false });
		steps = foldProgress(steps, { stage: 'Starting the models', done: 0, total: 0 });
		expect(downloadOf(steps)?.finished).toBe(true);
		expect(steps.lines).toBeUndefined();
		steps = foldProgress(steps, { stage: 'Reading lines', done: 6, total: 23 });
		expect(steps.lines).toEqual({ done: 6, total: 23 });
		expect(steps.starting).toBe(true);
	});

	it('has no download row when the models were cached', () => {
		const steps = foldProgress(NO_STEPS, { stage: 'Reading lines', done: 0, total: 9 });
		expect(downloadOf(steps)).toBeUndefined();
	});

	it('leaves the total unknown while a file has not said its size', () => {
		const steps = foldProgress(NO_STEPS, { stage: 'Downloading dictionary', done: 5e4, total: 0 });
		expect(downloadOf(steps)).toEqual({ done: 5e4, total: 0, finished: false });
	});

	it('ignores a stage it does not know', () => {
		expect(foldProgress(NO_STEPS, { stage: 'Thinking', done: 1, total: 2 })).toBe(NO_STEPS);
	});
});
