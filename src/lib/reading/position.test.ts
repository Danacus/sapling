import { describe, expect, it } from 'vitest';

import type { ReadingWord } from './annotate';
import { offersReading, offsetOf, wordAt } from './position';

const words: ReadingWord[] = [
	{ text: '你', reading: 'nǐ', key: '你', status: 'plain' },
	{ text: '叫', reading: 'jiào', key: '叫', status: 'plain' },
	{ text: '什么', reading: 'shénme', key: '什么', status: 'plain' },
	{ text: '？', reading: null, status: 'plain' }
];

describe('wordAt and offsetOf', () => {
	it('finds the word covering an offset, and the offset a word starts at', () => {
		expect(wordAt(words, 2)?.index).toBe(2);
		expect(wordAt(words, 3)?.index).toBe(2);
		expect(wordAt(words, 4)?.index).toBe(3);
		expect(wordAt(words, 5)).toBeUndefined();
		expect(offsetOf(words, 2)).toBe(2);
		expect(offsetOf(words, 3)).toBe(4);
		expect(offsetOf(words, 0)).toBe(0);
	});
});

describe('offersReading', () => {
	it('is for letters outside the Latin script', () => {
		expect(offersReading('什么')).toBe(true);
		expect(offersReading('niño')).toBe(false);
		expect(offersReading('T恤')).toBe(false);
		expect(offersReading('123')).toBe(false);
	});
});
