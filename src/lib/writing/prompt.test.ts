import { describe, expect, it } from 'vitest';

import { zhRomanizer } from '$lib/romanize/zh';

import { levelSetup, LEVELS } from './levels';
import { blankedWord, readingInWord } from './prompt';

describe('blankedWord', () => {
	it('blanks the character and keeps the rest', () => {
		expect(blankedWord('学生', '学')).toEqual([
			{ text: '学', blank: true },
			{ text: '生', blank: false }
		]);
		expect(blankedWord('大学生', '学')).toEqual([
			{ text: '大', blank: false },
			{ text: '学', blank: true },
			{ text: '生', blank: false }
		]);
	});

	it('blanks every occurrence, so the answer never shows', () => {
		expect(blankedWord('谢谢', '谢')).toEqual([
			{ text: '谢', blank: true },
			{ text: '谢', blank: true }
		]);
	});
});

describe('readingInWord', () => {
	it('reads the character inside its word', () => {
		expect(readingInWord(zhRomanizer, '学生', '生')).toBe('shēng');
		// Context settles the polyphone.
		expect(readingInWord(zhRomanizer, '银行', '行')).toBe('háng');
		expect(readingInWord(zhRomanizer, '自行车', '行')).toBe('xíng');
	});

	it('is nothing without a romanizer or the character', () => {
		expect(readingInWord(null, '学生', '学')).toBeNull();
		expect(readingInWord(zhRomanizer, '学生', '中')).toBeNull();
	});
});

describe('levelSetup', () => {
	it('draws four rungs, from a demo to bare recall', () => {
		expect(LEVELS).toHaveLength(4);
		expect(levelSetup(0)).toMatchObject({ demo: true, outline: true, hintAfter: 1 });
		expect(levelSetup(1)).toMatchObject({ demo: false, outline: true, hintAfter: 3 });
		expect(levelSetup(2)).toMatchObject({ outline: false, hintAfter: 3 });
		expect(levelSetup(3)).toMatchObject({ outline: false, hintAfter: false });
		expect(levelSetup(9)).toBe(LEVELS[3]);
	});
});
